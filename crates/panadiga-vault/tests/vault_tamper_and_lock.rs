#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use panadiga_bench::stream::OpKind;
use panadiga_vault::{
    GENESIS_PREV_HASH, JOURNAL_FILENAME, JOURNAL_SUBDIR, Journal, JournalActor, JournalError,
    OpBeginParams, OpOutcome, VaultLock, VaultLockMode, compute_journal_entry_hash,
};

static VAULT_TEST_SEQ: AtomicU64 = AtomicU64::new(0);

fn scratch_vault_dir(label: &str) -> PathBuf {
    let id = VAULT_TEST_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "panadiga_vault_int_{label}_{}_{}",
        std::process::id(),
        id
    ));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn journal_chain_detects_single_byte_tamper() {
    let vault_dir = scratch_vault_dir("tamper");
    {
        let mut journal = Journal::open(&vault_dir, JournalActor::Cli, 1_000).expect("open vault");
        journal
            .append_op_begin(OpBeginParams {
                op_id: "op_t1".into(),
                contract_hash: "DEAD0001".into(),
                op_kind: OpKind::NorDump,
                target: "SA0..SA141".into(),
                ts_ms: 1_010,
                ..Default::default()
            })
            .expect("append begin");
        journal
            .append_op_end(
                "op_t1",
                "DEAD0001",
                OpOutcome::Ok,
                40,
                Some("012345".into()),
                None,
                None,
                1_050,
            )
            .expect("append end");
    }

    let ok_rep = Journal::verify_readonly(&vault_dir).expect("verify intact");
    assert!(ok_rep.valid);
    assert_eq!(ok_rep.seq, 2);

    let ops_path = vault_dir.join(JOURNAL_SUBDIR).join(JOURNAL_FILENAME);
    let original = fs::read_to_string(&ops_path).expect("read ops.jsonl");
    let tampered = original.replacen("SA0..SA141", "SA0..SA142", 1);
    assert_ne!(original, tampered);
    fs::write(&ops_path, tampered).expect("write tampered ops.jsonl");

    let bad_rep = Journal::verify_readonly(&vault_dir);
    assert!(matches!(
        bad_rep,
        Err(JournalError::ChainCorrupted {
            line: 1,
            expected_seq: 1
        })
    ));
    let _ = fs::remove_dir_all(&vault_dir);
}

#[test]
fn vault_lock_allows_shared_readers_blocks_exclusive_and_hashes_deterministically() {
    let vault_dir = scratch_vault_dir("locks");
    {
        let s1 = VaultLock::try_acquire(&vault_dir, VaultLockMode::Shared, "reader-1")
            .expect("first shared lock");
        let s2 = VaultLock::try_acquire(&vault_dir, VaultLockMode::Shared, "reader-2")
            .expect("second shared lock");
        assert_eq!(s1.mode(), VaultLockMode::Shared);
        assert_eq!(s2.mode(), VaultLockMode::Shared);
        assert!(matches!(
            VaultLock::try_acquire(&vault_dir, VaultLockMode::Exclusive, "writer"),
            Err(JournalError::VaultLocked { .. })
        ));
    }

    let ex = VaultLock::try_acquire(&vault_dir, VaultLockMode::Exclusive, "writer")
        .expect("exclusive lock after shared drop");
    assert_eq!(ex.mode(), VaultLockMode::Exclusive);
    drop(ex);

    let h1 = compute_journal_entry_hash(1, 1, GENESIS_PREV_HASH, br#"{"k":1}"#);
    let h2 = compute_journal_entry_hash(1, 2, GENESIS_PREV_HASH, br#"{"k":1}"#);
    let h3 = compute_journal_entry_hash(1, 1, &"a".repeat(64), br#"{"k":1}"#);
    let h4 = compute_journal_entry_hash(1, 1, GENESIS_PREV_HASH, br#"{"k":2}"#);
    assert_eq!(h1.len(), 64);
    assert!(
        h1.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    );
    assert_ne!(h1, h2);
    assert_ne!(h1, h3);
    assert_ne!(h1, h4);
    let _ = fs::remove_dir_all(&vault_dir);
}

#[test]
fn newline_terminated_corrupt_tail_unknown_fields_and_owner_sidecar_rejected() {
    use panadiga_vault::{JournalBody, JournalEnvelope, JournalEvent, VAULT_OWNER_FILENAME};
    use std::io::Write;

    let vault_dir = scratch_vault_dir("corrupt_tail");
    {
        let mut journal = Journal::open(&vault_dir, JournalActor::Cli, 1_000).expect("open vault");
        assert!(vault_dir.join(VAULT_OWNER_FILENAME).is_file());
        journal
            .append_op_begin(OpBeginParams {
                op_id: "op_tail".into(),
                contract_hash: "ABCD1234".into(),
                op_kind: OpKind::NorDump,
                target: "SA0..SA141".into(),
                ts_ms: 1_020,
                ..Default::default()
            })
            .unwrap();
        journal
            .append_op_end(
                "op_tail",
                "ABCD1234",
                OpOutcome::Ok,
                10,
                None,
                None,
                None,
                1_030,
            )
            .unwrap();
    }

    // Complete '\n'-terminated malformed last line must return ChainCorrupted (never silently quarantined as crash tail)
    let ops_path = vault_dir.join(JOURNAL_SUBDIR).join(JOURNAL_FILENAME);
    {
        let mut f = fs::OpenOptions::new().append(true).open(&ops_path).unwrap();
        f.write_all(b"{\"v\":1,\"corrupt\":true}\n").unwrap();
    }
    assert!(matches!(
        Journal::verify_readonly(&vault_dir),
        Err(JournalError::ChainCorrupted {
            line: 3,
            expected_seq: 3
        })
    ));
    assert!(matches!(
        Journal::open(&vault_dir, JournalActor::Cli, 2_000),
        Err(JournalError::ChainCorrupted {
            line: 3,
            expected_seq: 3
        })
    ));

    // deny_unknown_fields blocks injected unknown keys
    let unknown_env = r#"{"v":1,"seq":1,"prev_hash":"0","entry_hash":"0","extra":42,"body":{"ts_ms":1,"op_id":"x","contract_hash":"y","actor":"cli","event":{"kind":"op_checkpoint","phase":"p","done_units":1,"total_units":1}}}"#;
    assert!(serde_json::from_str::<JournalEnvelope<JournalBody>>(unknown_env).is_err());
    let unknown_ev =
        r#"{"kind":"op_checkpoint","phase":"p","done_units":1,"total_units":1,"injected":true}"#;
    assert!(serde_json::from_str::<JournalEvent>(unknown_ev).is_err());

    let _ = fs::remove_dir_all(&vault_dir);
}
