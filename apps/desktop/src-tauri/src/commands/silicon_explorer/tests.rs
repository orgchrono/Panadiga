use super::{
    OpKind, PanadigaBackendState, Path, VolatilePatchOp, parse_u32_radix,
    require_destructive_nonce, resolve_evidence_log_path, silicon_explorer_replay_log,
    silicon_explorer_validate_address,
};

#[test]
fn silicon_explorer_replays_live_logs_and_blocks_dangerous_regions() {
    let vol = silicon_explorer_replay_log("volatile_patch".to_string()).expect("volatile");
    assert!(vol.main3060np_osd_caveat.is_some());
    assert!(!vol.dd_reads.is_empty());

    let diag = silicon_explorer_replay_log("video_osd_diag".to_string()).expect("diag");
    assert!(diag.bcu_fault.is_some());
    assert!(diag.standby_gate_tripped);

    for (addr, kind) in [
        ("0xC000100C", "read"),
        ("0xDC0F0000", "write"),
        ("0xD4004000", "read"),
        ("0x80000000", "write"),
        ("0x84000000", "write"),
    ] {
        let chk = silicon_explorer_validate_address(addr.into(), 4, kind.into()).expect("chk");
        assert!(!chk.allowed, "must block {kind} at {addr}");
    }
}

#[test]
fn silicon_explorer_nonce_normalizes_canonical_hex_and_blocks_missing_or_mismatched_nonce() {
    let state = PanadigaBackendState::default();
    let other_state = PanadigaBackendState::default();
    state
        .silicon_undo
        .with_lock(|guard| guard.push(VolatilePatchOp::write_u16(0x9050_0000, 0x40F0)));
    assert!(other_state.silicon_undo.with_lock(|guard| guard.is_empty()));

    let canonical_target = format!("0x{:08X}", parse_u32_radix("0x570df34a").unwrap());
    let patch_digest =
        panadiga_core::bench::canonical_nonce_digest("ndb_volatile_patch", "COM10:u16:40F0");
    assert!(
        crate::commands::hardware_diag::issue_operation_nonce_with_state(
            &state,
            &crate::commands::hardware_diag::RequestOperationNonceDto {
                op_kind: OpKind::RamProbe,
                target: canonical_target.clone(),
                input_sha256: "40F0".to_string(),
            },
        )
        .is_err()
    );
    let challenge = crate::commands::hardware_diag::issue_operation_nonce_with_state(
        &state,
        &crate::commands::hardware_diag::RequestOperationNonceDto {
            op_kind: OpKind::RamProbe,
            target: canonical_target.clone(),
            input_sha256: patch_digest.clone(),
        },
    )
    .expect("issue nonce");
    assert!(
        require_destructive_nonce(
            &state,
            None,
            OpKind::RamProbe,
            &canonical_target,
            &patch_digest,
        )
        .is_err()
    );
    assert!(
        require_destructive_nonce(
            &state,
            Some(&challenge.nonce_id),
            OpKind::RamProbe,
            &canonical_target,
            &patch_digest,
        )
        .is_ok()
    );
    assert!(
        require_destructive_nonce(
            &state,
            Some(&challenge.nonce_id),
            OpKind::RamProbe,
            &canonical_target,
            &patch_digest,
        )
        .is_err()
    );
}

#[test]
fn resolve_evidence_log_path_allows_only_log_files_under_curated_dirs() {
    let root = Path::new(".");
    assert!(resolve_evidence_log_path(root, "docs/debug_logs/sample.log").is_ok());
    assert!(resolve_evidence_log_path(root, "docs/evidence/sample.log").is_ok());
    assert!(resolve_evidence_log_path(root, "volatile_patch").is_ok());
    assert!(resolve_evidence_log_path(root, "docs/INDEX.md").is_err());
    assert!(resolve_evidence_log_path(root, "docs/evidence/bgo.json").is_err());
    assert!(resolve_evidence_log_path(root, "docs/../Cargo.toml").is_err());
}

#[test]
fn ensure_replay_path_in_evidence_dirs_enforces_canonical_containment() {
    let base = std::env::temp_dir().join(format!(
        "panadiga_silicon_replay_scope_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&base);
    let debug_dir = base.join("docs/debug_logs");
    std::fs::create_dir_all(&debug_dir).expect("mkdir");
    let ok_log = debug_dir.join("ok.log");
    let outside_log = base.join("outside.log");
    std::fs::write(&ok_log, b"ok").expect("write ok");
    std::fs::write(&outside_log, b"bad").expect("write outside");

    assert!(super::ensure_replay_path_in_evidence_dirs(&base, &ok_log).is_ok());
    assert!(super::ensure_replay_path_in_evidence_dirs(&base, &outside_log).is_err());
    assert!(super::ensure_replay_path_in_evidence_dirs(&base.join("empty_root"), &ok_log).is_err());
    let _ = std::fs::remove_dir_all(&base);
}
