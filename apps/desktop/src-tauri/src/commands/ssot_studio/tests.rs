use panadiga_core::bench::{OpKind, canonical_nonce_digest};

use crate::commands::hardware_diag::{
    RequestOperationNonceDto, issue_operation_nonce_with_state, require_destructive_nonce,
};
use crate::pico::erase::backup::sha256_hex;
use crate::state::PanadigaBackendState;

use super::{
    atomic_write_bundle_checked, ssot_studio_get_bundle_with_state, ssot_studio_validate_config,
};

#[test]
fn studio_bundle_loads_and_blocks_lethal_mmio_and_ipl_writes() {
    let state = PanadigaBackendState::default();
    let bundle = ssot_studio_get_bundle_with_state(&state).expect("bundle");
    assert_eq!(bundle.config.prompt, "DIGAOS>");
    assert!(
        bundle
            .config
            .soc_targets
            .iter()
            .any(|s| s.soc_core_id == "mn10300_am34")
    );

    let pretty = format!(
        "{}\n",
        serde_json::to_string_pretty(&bundle.config).expect("pretty")
    );
    let valid_res = ssot_studio_validate_config(pretty.clone()).expect("validate ok");
    assert!(valid_res.valid);
    assert_eq!(valid_res.payload_sha256, sha256_hex(pretty.as_bytes()));

    let payload_digest = canonical_nonce_digest("digaos_ssot", &valid_res.payload_sha256);
    let issued_for_wrong_check = issue_operation_nonce_with_state(
        &state,
        &RequestOperationNonceDto {
            op_kind: OpKind::ProfilePromote,
            target: "digaos_ssot".to_string(),
            input_sha256: payload_digest.clone(),
        },
    )
    .expect("issue nonce 1");
    let wrong_hash_digest = canonical_nonce_digest("digaos_ssot", &valid_res.contract_hash_hex);
    assert!(
        require_destructive_nonce(
            &state,
            Some(&issued_for_wrong_check.nonce_id),
            OpKind::ProfilePromote,
            "digaos_ssot",
            &wrong_hash_digest,
        )
        .is_err()
    );
    let issued_valid = issue_operation_nonce_with_state(
        &state,
        &RequestOperationNonceDto {
            op_kind: OpKind::ProfilePromote,
            target: "digaos_ssot".to_string(),
            input_sha256: payload_digest.clone(),
        },
    )
    .expect("issue nonce 2");
    assert!(
        require_destructive_nonce(
            &state,
            Some(&issued_valid.nonce_id),
            OpKind::ProfilePromote,
            "digaos_ssot",
            &payload_digest,
        )
        .is_ok()
    );

    let mut cfg = bundle.config.clone();
    cfg.power_profiles[0]
        .allowed_mmio_writes
        .push(panadiga_core::ssot::DigaOsMmioRangeSpec {
            start: 0xC000_100C,
            size: 4,
            note: "lethal probe".to_string(),
        });
    let bad_json = serde_json::to_string(&cfg).expect("serialize");
    let res = ssot_studio_validate_config(bad_json).expect("validate");
    assert!(!res.valid);
    assert!(
        res.errors.iter().any(|e| e.contains("0xC000100C")),
        "errors={:?}",
        res.errors
    );

    let mut ipl_cfg = bundle.config;
    ipl_cfg.power_profiles[0]
        .allowed_mmio_writes
        .push(panadiga_core::ssot::DigaOsMmioRangeSpec {
            start: 0x8000_0000,
            size: 4,
            note: "ipl block".to_string(),
        });
    let res_ipl = ssot_studio_validate_config(serde_json::to_string(&ipl_cfg).expect("json"))
        .expect("validate ipl");
    assert!(!res_ipl.valid);
}

#[test]
fn atomic_write_bundle_rolls_back_all_targets_on_mid_commit_failure() {
    struct TempDirGuard(std::path::PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let dir_path =
        std::env::temp_dir().join(format!("panadiga_ssot_atomic_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir_path);
    std::fs::create_dir_all(&dir_path).expect("tempdir");
    let guard = TempDirGuard(dir_path.clone());

    let p0 = guard.0.join("default_digaos_config.json");
    let p1 = guard.0.join("generated/digaos_ssot.h");
    let p2 = guard.0.join("generated/digaos.ts");
    std::fs::create_dir_all(p1.parent().unwrap()).unwrap();
    std::fs::write(&p0, b"ORIG_JSON").unwrap();
    std::fs::write(&p1, b"ORIG_H").unwrap();
    std::fs::write(&p2, b"ORIG_TS").unwrap();

    let targets = [
        (p0.as_path(), b"NEW_JSON".as_slice()),
        (p1.as_path(), b"NEW_H".as_slice()),
        (p2.as_path(), b"NEW_TS".as_slice()),
    ];
    let err = atomic_write_bundle_checked(&targets, Some(1))
        .expect_err("mid-commit error must trigger rollback");
    assert!(err.to_string().contains("rolled back"), "{err}");

    assert_eq!(std::fs::read(&p0).unwrap(), b"ORIG_JSON");
    assert_eq!(std::fs::read(&p1).unwrap(), b"ORIG_H");
    assert_eq!(std::fs::read(&p2).unwrap(), b"ORIG_TS");

    atomic_write_bundle_checked(&targets, None).expect("clean commit succeeds");
    assert_eq!(std::fs::read(&p0).unwrap(), b"NEW_JSON");
    assert_eq!(std::fs::read(&p1).unwrap(), b"NEW_H");
    assert_eq!(std::fs::read(&p2).unwrap(), b"NEW_TS");
}
