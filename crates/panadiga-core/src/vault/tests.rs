#![deny(unsafe_code)]

use std::fs;
use std::path::PathBuf;

use super::*;
use crate::constants::{AM34_FLASH_SIZE, PANA_FEISTEL_ROUND_KEY_32B};
use crate::crypto::{
    ExtrheadCryptMode, FrmContainerMode, FrmPackModule, pack_extrhead, pack_frm_with_key,
};
use crate::re::unbrick_sd_kit::build_cleanroom_digadiag;

#[test]
fn vault_enforces_raw_vs_frm_vs_recompiled_segregation_immutability_and_nor_drv_extraction() {
    let root = std::env::temp_dir().join(format!("panadiga_vault_test_{}", std::process::id()));
    let _ = remove_dir_all_readonly_safe(&root);
    let manifest = init_vault_session(
        &root,
        "DMR-EH55",
        SdLoaderProfile::Ver061RawSd48,
        Some("eh55_demo"),
    )
    .unwrap();
    let sdir = PathBuf::from(&manifest.session_dir);
    assert!(sdir.join("raw").is_dir());
    assert!(sdir.join("frm").is_dir());
    assert!(sdir.join("recompiled").is_dir());
    assert_eq!(manifest.current_step, StrictWorkflowStep::BuildCleanroomSd);

    // Raw/ rejects .FRM; Frm/ rejects .bin
    assert!(
        ingest_vault_artifact(&sdir, b"abc", "PANA_DVD.FRM", VaultBucket::Raw, "t", None).is_err()
    );
    assert!(
        ingest_vault_artifact(&sdir, b"abc", "nor_8mb.bin", VaultBucket::Frm, "t", None).is_err()
    );

    // Recompiled/ fails closed without passed PreWriteGateReport
    assert!(
        ingest_vault_artifact(
            &sdir,
            b"patched",
            "MAIN_PAT.bin",
            VaultBucket::Recompiled,
            "t",
            None
        )
        .is_err()
    );

    // Auto-classify .FRM vs .bin without altering originals
    let staging = root.join("src");
    fs::create_dir_all(&staging).unwrap();
    let frm_src = staging.join("PANA_DVD.FRM");
    let (frm_bytes, _) = pack_frm_with_key(
        &[FrmPackModule::new("MAIN", b"EH55".to_vec())],
        FrmContainerMode::Dvd,
        None,
        &PANA_FEISTEL_ROUND_KEY_32B,
    )
    .unwrap();
    fs::write(&frm_src, &frm_bytes).unwrap();
    let rec_frm = auto_classify_and_ingest_file(&sdir, &frm_src, None, "user_frm", None).unwrap();
    assert_eq!(rec_frm.bucket, VaultBucket::Frm);

    // Immutability conflict: overwriting raw dump with different content must fail!
    ingest_vault_artifact(
        &sdir,
        b"NOR1",
        "nor_8mb.bin",
        VaultBucket::Raw,
        "pico",
        None,
    )
    .unwrap();
    assert!(
        ingest_vault_artifact(
            &sdir,
            b"NOR2",
            "nor_8mb.bin",
            VaultBucket::Raw,
            "pico",
            None
        )
        .is_err()
    );

    // Recompiled artifact succeeds when Mn103Vm gate passes
    let cr = build_cleanroom_digadiag(SdLoaderProfile::Ver061RawSd48).unwrap();
    let rec_re = ingest_vault_artifact(
        &sdir,
        &cr.bytes,
        "DIGADIAG.FRM",
        VaultBucket::Recompiled,
        "cleanroom",
        Some(&cr.emu_gate),
    )
    .unwrap();
    assert!(rec_re.emu_verified);
    assert!(
        sdir.join("recompiled")
            .join("emu_gate_report.json")
            .is_file()
    );

    // Extract DRV EXTRHEAD directly from synthetic 8 MiB NOR capture
    let drv_eh = pack_extrhead(
        &vec![0x33u8; 2048],
        "DRV ",
        0x9020_2000,
        "S211",
        ExtrheadCryptMode::Drv,
        16,
        1,
    )
    .unwrap();
    let mut nor = vec![0xFFu8; AM34_FLASH_SIZE as usize];
    nor[0x08_0000..0x08_0000 + drv_eh.len()].copy_from_slice(&drv_eh);
    let rec_drv = extract_nor_drv_into_vault(&sdir, &nor).unwrap();
    assert_eq!(rec_drv.filename, "drv_from_nor.bin");

    // Verify WORM read-only enforcement on raw/ and frm/ + chained ops.jsonl journal integrity
    assert!(
        fs::metadata(sdir.join("raw").join("nor_8mb.bin"))
            .unwrap()
            .permissions()
            .readonly()
    );
    assert!(
        fs::metadata(sdir.join("frm").join("PANA_DVD.FRM"))
            .unwrap()
            .permissions()
            .readonly()
    );
    assert!(
        fs::metadata(sdir.join("raw").join("drv_from_nor.bin"))
            .unwrap()
            .permissions()
            .readonly()
    );
    assert!(sdir.join("journal").join("ops.jsonl").is_file());
    let j_rep = verify_vault_session_journal(&sdir).unwrap();
    assert!(j_rep.valid);
    assert!(j_rep.seq >= 2);
    assert_ne!(j_rep.head_hash, panadiga_vault::GENESIS_PREV_HASH);

    let sessions = list_vault_sessions(&root).unwrap();
    assert_eq!(sessions.len(), 1);

    // R3 checks: gate field/sha enforcement, reserved filenames, DOS device names, controls, and case-insensitive dedup
    let mut bad_mmio_gate = cr.emu_gate.clone();
    bad_mmio_gate.lethal_mmio_blocked = false;
    assert!(
        ingest_vault_artifact(
            &sdir,
            &cr.bytes,
            "BAD_MMIO.FRM",
            VaultBucket::Recompiled,
            "test",
            Some(&bad_mmio_gate)
        )
        .is_err()
    );
    let mut bad_sha_gate = cr.emu_gate.clone();
    bad_sha_gate.artifact_sha256 = "0".repeat(64);
    assert!(
        ingest_vault_artifact(
            &sdir,
            &cr.bytes,
            "BAD_SHA.FRM",
            VaultBucket::Recompiled,
            "test",
            Some(&bad_sha_gate)
        )
        .is_err()
    );
    assert!(
        ingest_vault_artifact(
            &sdir,
            &cr.bytes,
            "emu_gate_report.json",
            VaultBucket::Recompiled,
            "test",
            Some(&cr.emu_gate)
        )
        .is_err()
    );
    assert!(validate_safe_segment("bad\rname.bin", "artifact").is_err());
    assert!(validate_safe_segment("CON.bin", "artifact").is_err());
    assert!(validate_safe_segment("CON .txt", "artifact").is_err());
    assert!(validate_safe_segment("NUL..bin", "artifact").is_err());
    assert!(validate_safe_segment("COM1 .log", "artifact").is_err());
    assert!(validate_safe_segment("LPT1", "artifact").is_err());

    // WORM overwrite conflict in raw/ must fail closed while holding lock and log error in journal
    assert!(
        ingest_vault_artifact(
            &sdir,
            b"tampered-nor-bytes",
            "drv_from_nor.bin",
            VaultBucket::Raw,
            "worm_conflict_test",
            None
        )
        .is_err()
    );
    let post_conflict_journal = verify_vault_session_journal(&sdir).unwrap();
    assert!(post_conflict_journal.valid);

    ingest_vault_artifact(
        &sdir,
        &cr.bytes,
        "digadiag.frm",
        VaultBucket::Recompiled,
        "case_dedup",
        Some(&cr.emu_gate),
    )
    .unwrap();
    let updated = load_vault_session(&sdir).unwrap();
    assert_eq!(
        updated
            .recompiled_artifacts
            .iter()
            .filter(|r| r.filename.eq_ignore_ascii_case("DIGADIAG.FRM"))
            .count(),
        1
    );

    // A-11: Exclusive VaultLock prevents manifest race clobbering across RMW cycles
    {
        let _held = VaultLock::try_acquire(&sdir, VaultLockMode::Exclusive, "holder").unwrap();
        assert!(
            mark_workflow_step_complete(&sdir, StrictWorkflowStep::OrganizeAndRecompile).is_err()
        );
        assert!(record_session_emu_gate(&sdir, &cr.emu_gate).is_err());
    }

    // A-13: extract_nor_drv_into_vault_with_actor supports explicit actor without colliding
    let sdir2 = init_vault_session(
        &root,
        "DMR-EH55",
        SdLoaderProfile::Ver061RawSd48,
        Some("eh55_actor"),
    )
    .unwrap()
    .session_dir;
    let s2 = std::path::PathBuf::from(sdir2);
    let rec_mcp = extract_nor_drv_into_vault_with_actor(&s2, &nor, JournalActor::Mcp).unwrap();
    assert_eq!(rec_mcp.filename, "drv_from_nor.bin");
    let ops_log = fs::read_to_string(s2.join("journal").join("ops.jsonl")).unwrap();
    assert!(ops_log.contains("\"actor\":\"mcp\""), "ops_log={ops_log}");

    remove_dir_all_readonly_safe(&root).unwrap();
}
