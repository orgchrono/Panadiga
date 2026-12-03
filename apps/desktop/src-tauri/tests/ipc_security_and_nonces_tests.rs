#![deny(unsafe_code)]

use panadiga_core::bench::OpKind;
use panadiga_core::constants::resolve_workspace_root;
use panadiga_lib::commands::constants::{
    EVENT_BGO_REPAIR_PROGRESS, EVENT_DAVIS_PROBE_RESULT, EVENT_HDD_FLASH_PROGRESS,
    EVENT_NOR_DUMP_PROGRESS,
};
use panadiga_lib::commands::frm_pack::{PackFrmRequestDto, pack_frm_command};
use panadiga_lib::commands::hardware::execute_bootsel_reboot_guarded;
use panadiga_lib::commands::hardware_diag::{
    PicoEh55BgoRepairRequestDto, RequestOperationNonceDto, consume_operation_nonce_with_state,
    issue_operation_nonce_with_state, parse_davis_boot_mode, sanitize_clean_pico_port,
};
use panadiga_lib::commands::storage::FlashEh55HddSafeRequestDto;
use panadiga_lib::commands::unbrick::InspectRegionCalibrationRequestDto;
use serde_json::json;
use std::fs;
use std::path::PathBuf;

#[test]
fn event_constants_and_dto_camelcase_serde_contracts_match() {
    assert_eq!(EVENT_HDD_FLASH_PROGRESS, "hdd://flash-progress");
    assert_eq!(EVENT_NOR_DUMP_PROGRESS, "nor://dump-progress");
    assert_eq!(EVENT_BGO_REPAIR_PROGRESS, "bgo://repair-progress");
    assert_eq!(EVENT_DAVIS_PROBE_RESULT, "davis://probe-result");

    let reg_req: InspectRegionCalibrationRequestDto = serde_json::from_value(json!({
        "preset": "br-pal-m",
        "tvStandard": "pal-m",
        "devBinPath": "DEV.BIN"
    }))
    .unwrap();
    assert_eq!(reg_req.tv_standard.as_deref(), Some("pal-m"));

    let flash_req: FlashEh55HddSafeRequestDto = serde_json::from_value(json!({
        "devicePath": "\\\\.\\PhysicalDrive1",
        "confirmDiskModelToken": "PhysicalDrive1",
        "backupDir": "bkp",
        "expectedMinGb": 240,
        "expectedMaxGb": 260,
        "allowExtended4tb": false
    }))
    .unwrap();
    assert_eq!(flash_req.confirm_disk_model_token, "PhysicalDrive1");
    assert_eq!(flash_req.allow_extended_4tb, Some(false));

    let bgo_rep: PicoEh55BgoRepairRequestDto = serde_json::from_value(json!({
        "norPath": "nor.bin",
        "dryRunOnly": true,
        "confirmToken": "CONFIRM_UPPER_NOR",
        "runBootTraceMs": 15000
    }))
    .unwrap();
    assert!(bgo_rep.dry_run_only);
    assert_eq!(bgo_rep.run_boot_trace_ms, Some(15000));
}

#[test]
fn operation_nonce_requires_single_use_exact_binding() {
    use panadiga_core::bench::canonical_nonce_digest;
    let state = panadiga_lib::state::PanadigaBackendState::new();
    let plan_hash = canonical_nonce_digest("bgo_repair", "live_plan");
    let other_hash = canonical_nonce_digest("bgo_repair", "other_plan");
    assert!(
        issue_operation_nonce_with_state(
            &state,
            &RequestOperationNonceDto {
                op_kind: OpKind::NorWrite,
                target: "SA26..SA70".into(),
                input_sha256: "live_plan".into(),
            },
        )
        .is_err(),
        "short placeholder must fail SHA-256 hex check"
    );
    assert!(
        consume_operation_nonce_with_state(
            &state,
            None,
            OpKind::NorWrite,
            "SA26..SA70",
            &plan_hash,
            true
        )
        .is_err()
    );
    let bad_target = issue_operation_nonce_with_state(
        &state,
        &RequestOperationNonceDto {
            op_kind: OpKind::NorWrite,
            target: "SA26..SA70".into(),
            input_sha256: plan_hash.clone(),
        },
    )
    .unwrap();
    assert!(
        consume_operation_nonce_with_state(
            &state,
            Some(&bad_target.nonce_id),
            OpKind::NorWrite,
            "SA26..SA71",
            &plan_hash,
            true
        )
        .is_err()
    );
    assert!(
        consume_operation_nonce_with_state(
            &state,
            Some(&bad_target.nonce_id),
            OpKind::NorWrite,
            "SA26..SA70",
            &plan_hash,
            true
        )
        .is_err()
    );

    let bad_input = issue_operation_nonce_with_state(
        &state,
        &RequestOperationNonceDto {
            op_kind: OpKind::NorWrite,
            target: "SA26..SA70".into(),
            input_sha256: plan_hash.clone(),
        },
    )
    .unwrap();
    assert!(
        consume_operation_nonce_with_state(
            &state,
            Some(&bad_input.nonce_id),
            OpKind::NorWrite,
            "SA26..SA70",
            &other_hash,
            true
        )
        .is_err()
    );

    let issued = issue_operation_nonce_with_state(
        &state,
        &RequestOperationNonceDto {
            op_kind: OpKind::NorWrite,
            target: "SA26..SA70".into(),
            input_sha256: plan_hash.to_ascii_uppercase(),
        },
    )
    .unwrap();
    let consumed = consume_operation_nonce_with_state(
        &state,
        Some(&issued.nonce_id),
        OpKind::NorWrite,
        "SA26..SA70",
        &plan_hash,
        true,
    )
    .unwrap();
    assert_eq!(
        consumed.as_ref().map(|c| c.nonce_id.as_str()),
        Some(issued.nonce_id.as_str())
    );
    assert!(
        consume_operation_nonce_with_state(
            &state,
            Some(&issued.nonce_id),
            OpKind::NorWrite,
            "SA26..SA70",
            &plan_hash,
            true
        )
        .is_err()
    );
    assert_eq!(state.bench_stream.snapshot().seq, 0);
}

#[test]
fn desktop_security_invariants_csp_capabilities_gdb_and_nonces() {
    use panadiga_lib::commands::hardware_diag::require_destructive_nonce;

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let tauri_conf: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(manifest_dir.join("tauri.conf.json")).unwrap())
            .unwrap();
    let csp = tauri_conf["app"]["security"]["csp"]
        .as_str()
        .expect("CSP must be configured");
    assert!(!csp.contains("unsafe-inline"));
    assert!(csp.contains("connect-src 'self' ipc: http://ipc.localhost"));
    assert!(!csp.contains("https://"));
    assert!(!csp.contains("ws:"));
    for directive in [
        "object-src 'none'",
        "base-uri 'none'",
        "frame-ancestors 'none'",
        "form-action 'none'",
    ] {
        assert!(
            csp.contains(directive),
            "missing CSP directive: {directive}"
        );
    }

    let cap: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(manifest_dir.join("capabilities/default.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(cap["windows"], json!(["main"]));
    let perms: Vec<&str> = cap["permissions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(perms.contains(&"core:default"));
    assert!(perms.contains(&"core:event:allow-listen"));
    assert!(perms.contains(&"core:event:allow-unlisten"));
    assert!(perms.iter().all(|p| {
        !p.contains("shell:") && !p.contains("fs:") && !p.contains("dialog:") && !p.contains('*')
    }));

    let state = panadiga_lib::state::PanadigaBackendState::new();
    assert!(
        panadiga_lib::pico::start_gdb_bridge(&state, "COM10".into(), "0.0.0.0:3333".into())
            .is_err()
    );
    assert!(
        panadiga_lib::pico::start_gdb_bridge(&state, "COM10".into(), "192.168.1.10:3333".into())
            .is_err()
    );

    for (kind, target, raw_ref) in [
        (OpKind::NorWrite, "PhysicalDrive2", "hdd_img"),
        (
            OpKind::SdKitBuild,
            "PhysicalDrive9",
            "CONFIRM-PhysicalDrive9",
        ),
        (OpKind::RamProbe, "master", "COM10"),
    ] {
        let input_ref = panadiga_core::bench::canonical_nonce_digest("test_op", raw_ref);
        assert!(require_destructive_nonce(&state, None, kind, target, &input_ref).is_err());
        let ch = issue_operation_nonce_with_state(
            &state,
            &RequestOperationNonceDto {
                op_kind: kind,
                target: target.into(),
                input_sha256: input_ref.clone(),
            },
        )
        .unwrap();
        assert!(
            require_destructive_nonce(&state, Some(&ch.nonce_id), kind, "WRONG_TARGET", &input_ref)
                .is_err()
        );
        let fresh = issue_operation_nonce_with_state(
            &state,
            &RequestOperationNonceDto {
                op_kind: kind,
                target: target.into(),
                input_sha256: input_ref.clone(),
            },
        )
        .unwrap();
        assert!(
            require_destructive_nonce(&state, Some(&fresh.nonce_id), kind, target, &input_ref)
                .is_ok()
        );
        assert!(
            require_destructive_nonce(&state, Some(&fresh.nonce_id), kind, target, &input_ref)
                .is_err()
        );
    }

    let canon_target =
        panadiga_lib::pico::types::extract_port_name("  COM10 (Raspberry Pi Pico)  ");
    assert_eq!(canon_target, "COM10");
    for (domain, payload) in [
        ("cold_break_in", "mode=2"),
        ("gdb_mode", "COM10"),
        ("breakin_mode", "mode=2"),
        ("gdb_bridge", "127.0.0.1:3333"),
        ("sc0_bridge", "115200:JIG:350"),
    ] {
        let digest = panadiga_core::bench::canonical_nonce_digest(domain, payload);
        assert!(
            require_destructive_nonce(&state, None, OpKind::RamProbe, &canon_target, &digest)
                .is_err()
        );
        let ch = issue_operation_nonce_with_state(
            &state,
            &RequestOperationNonceDto {
                op_kind: OpKind::RamProbe,
                target: canon_target.clone(),
                input_sha256: digest.clone(),
            },
        )
        .unwrap();
        assert!(
            require_destructive_nonce(
                &state,
                Some(&ch.nonce_id),
                OpKind::RamProbe,
                "COM10",
                &digest
            )
            .is_ok()
        );
    }
}

#[test]
fn mutating_ipc_guards_reject_injection_non_canonical_ports_and_serial_races() {
    assert_eq!(parse_davis_boot_mode(Some("NORMAL")).unwrap(), "NORMAL");
    assert_eq!(parse_davis_boot_mode(Some("passive")).unwrap(), "PASSIVE");
    assert_eq!(parse_davis_boot_mode(Some("jig:3500")).unwrap(), "JIG:3500");
    for bad_boot in [
        "NORMAL\r\nBOOTSEL",
        "NORMAL;FAST_WRITE",
        "JIG:0",
        "JIG:60001",
    ] {
        assert!(
            parse_davis_boot_mode(Some(bad_boot)).is_err(),
            "parse_davis_boot_mode must reject {bad_boot:?}"
        );
    }

    assert_eq!(
        sanitize_clean_pico_port(Some("  COM10 (Raspberry Pi Pico)  "), "missing").unwrap(),
        "COM10"
    );
    for bad_port in [
        None,
        Some("   "),
        Some("COM10\r\nBOOTSEL"),
        Some("COM10;FAST_WRITE"),
        Some("COM10|echo"),
    ] {
        assert!(
            sanitize_clean_pico_port(bad_port, "missing").is_err(),
            "sanitize_clean_pico_port must reject {bad_port:?}"
        );
    }

    let boot_state = panadiga_lib::state::PanadigaBackendState::new();
    let mut seen_port = String::new();
    let msg = execute_bootsel_reboot_guarded(
        &boot_state,
        "  COM10 (Raspberry Pi Pico)  ",
        |clean_port| {
            assert!(
                boot_state.serial.try_with_lock(|| ()).is_none(),
                "exclusive serial lock must be held during BOOTSEL reboot"
            );
            seen_port = clean_port.to_string();
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(seen_port, "COM10");
    assert!(msg.contains("COM10"));
    assert!(boot_state.serial.try_with_lock(|| ()).is_some());
    assert!(execute_bootsel_reboot_guarded(&boot_state, "   ", |_| Ok(())).is_err());
    assert!(execute_bootsel_reboot_guarded(&boot_state, "MOCK", |_| Ok(())).is_err());

    let ws_root = resolve_workspace_root();
    let make_pack_req = |out_path: String| PackFrmRequestDto {
        mode: "digadiag".into(),
        out_path,
        modules: Vec::new(),
        input_path: None,
        dst_addr: None,
        tag: None,
        build_name: None,
        hw_family: None,
        model_group: None,
        version_u16: None,
        target_flag: None,
    };
    for blocked in [
        ws_root.join("Cargo.toml").to_string_lossy().into_owned(),
        ws_root
            .join("firmware_and_images")
            .join("PANA_DVD.FRM")
            .to_string_lossy()
            .into_owned(),
        r"/\attacker\share\evil.frm".to_string(),
    ] {
        let err = pack_frm_command(make_pack_req(blocked.clone())).unwrap_err();
        let err_s = format!("{err:?}");
        assert!(
            !err_s.contains("exige arquivo binário de entrada"),
            "pack_frm_command write guard must reject {blocked}: {err_s}"
        );
    }
    let allowed_out = ws_root
        .join("unbrick_out")
        .join("ipc_allowlist_smoke.frm")
        .to_string_lossy()
        .into_owned();
    let err_allowed = pack_frm_command(make_pack_req(allowed_out)).unwrap_err();
    let err_allowed_s = format!("{err_allowed:?}");
    assert!(
        err_allowed_s.contains("exige arquivo binário de entrada"),
        "unbrick_out must pass IPC write allowlist and reach input check: {err_allowed_s}"
    );
}
