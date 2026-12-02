//! Panasonic DMR-EH55 DIGA Suite - SSOT, Granular Diagnostics & Reactive Streaming Commands

#![deny(unsafe_code)]

mod bench_control;
mod capture;
mod davis_ide;
mod eh55_bgo;
mod eh55_bgo_dto;
mod eh55_bgo_repair;
mod nvram_clean;
mod nvram_clean_steps;
mod telemetry;

pub use bench_control::*;
pub use capture::pico_capture_nvram_live;
pub use davis_ide::*;
pub use eh55_bgo::*;
pub use eh55_bgo_dto::*;
pub use eh55_bgo_repair::*;
pub use nvram_clean::*;
pub use telemetry::{set_pico_telemetry_stream, start_port_mutation_observer};

use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::Emitter;

use crate::commands::constants::{
    AM34_NVRAM_BASE, DEFAULT_DUMP_DIAGNOSTIC_CMD, EVENT_PICO_DIAG_RESULT, EVENT_PICO_SERIAL_LOG,
    EVENT_PICO_TELEMETRY, SOURCE_PICO_DIAG_DUMP, STATUS_REFRESH_COMMANDS,
    VDD_TARGET_FLOATING_CEIL_VOLTS, VDD_TARGET_MIN_VOLTS, VDD_ZERO_EPSILON_VOLTS,
};
use crate::commands::dto::{HardwareSsotSpecDto, build_hardware_ssot_spec};
use crate::commands::error::{IpcResult, PanadigaIpcError};
use crate::pico::diagnostics::{
    PicoDiagnosticResultDto, compose_and_validate_diagnostic_command, execute_diagnostic_on_port,
    parse_diagnostic_output,
};
use crate::state::{PanadigaBackendState, format_utc_hms};

/// Real-time serial log entry pushed over Tauri event `"pico://serial-log"`.
#[derive(Debug, Clone, Serialize)]
pub struct ReactiveSerialEventDto {
    pub id: String,
    pub timestamp: String,
    pub source: String,
    pub level: String,
    pub message: String,
}

fn epoch_millis_now() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

/// Returns the complete Hardware & Firmware Single Source of Truth (SSOT) specification.
#[tauri::command]
pub fn get_hardware_ssot_spec() -> IpcResult<HardwareSsotSpecDto> {
    Ok(build_hardware_ssot_spec())
}

/// Canonical diagnostic reply parser exposed over IPC so Android BLE / USB-OTG and Desktop CDC share `panadiga-core`.
#[tauri::command]
pub fn pico_parse_diagnostic_output(
    command_id: String,
    raw_command: String,
    raw_output: String,
    elapsed_ms: u64,
) -> IpcResult<PicoDiagnosticResultDto> {
    Ok(parse_diagnostic_output(
        &command_id,
        &raw_command,
        &raw_output,
        elapsed_ms,
    ))
}

pub(crate) fn validate_and_authorize_diagnostic_command(
    state: &PanadigaBackendState,
    port_name: &str,
    command_id: &str,
    arg: Option<&str>,
    nonce_id: Option<&str>,
) -> IpcResult<String> {
    let (_, validated_upper, _) = compose_and_validate_diagnostic_command(command_id, arg)?;
    if panadiga_core::pico::interactive_pico_command_requires_nonce(&validated_upper) {
        crate::commands::hardware::authorize_port_operation_nonce(
            state,
            port_name,
            nonce_id,
            panadiga_core::bench::OpKind::NorWrite,
            "pico_diag",
            &validated_upper,
        )?;
    }
    Ok(validated_upper)
}

/// Executes any granular Pico firmware command asynchronously without stalling the WebView UI,
/// pushing TX/RX logs, structured diagnostic output, and updated telemetry over Tauri events.
#[tauri::command]
pub async fn pico_execute_diagnostic(
    app: tauri::AppHandle,
    state: tauri::State<'_, PanadigaBackendState>,
    port_name: String,
    command_id: String,
    arg: Option<String>,
    nonce_id: Option<String>,
) -> IpcResult<PicoDiagnosticResultDto> {
    let validated_upper = validate_and_authorize_diagnostic_command(
        state.inner(),
        &port_name,
        &command_id,
        arg.as_deref(),
        nonce_id.as_deref(),
    )?;
    let backend = state.inner().clone();
    let cmd_preview = validated_upper;

    let _ = app.emit(
        EVENT_PICO_SERIAL_LOG,
        ReactiveSerialEventDto {
            id: format!("tx-{}", epoch_millis_now()),
            timestamp: format_utc_hms(),
            source: "HOST".to_string(),
            level: "tx".to_string(),
            message: format!("> {}", cmd_preview),
        },
    );

    let port_clone = port_name.clone();
    let cmd_clone = command_id.clone();
    let arg_clone = arg.clone();
    let exec_backend = backend.clone();

    let result = tauri::async_runtime::spawn_blocking(move || {
        execute_diagnostic_on_port(&exec_backend, &port_clone, &cmd_clone, arg_clone.as_deref())
    })
    .await
    .map_err(|e| {
        PanadigaIpcError::internal(format!("Falha interna ao aguardar diagnóstico Pico: {}", e))
    })??;

    let _ = app.emit(EVENT_PICO_DIAG_RESULT, &result);
    if result.command_id == DEFAULT_DUMP_DIAGNOSTIC_CMD && result.success {
        let bytes = panadiga_core::pico::cdc::parse_pico_dump_hex_to_bytes(&result.raw_output);
        if !bytes.is_empty() {
            let base_addr = result
                .dump_rows
                .first()
                .and_then(|row| {
                    u32::from_str_radix(
                        row.address
                            .trim_start_matches("0x")
                            .trim_start_matches("0X"),
                        16,
                    )
                    .ok()
                })
                .unwrap_or(AM34_NVRAM_BASE);
            let _ = capture::build_and_emit_live_nvram_capture(
                &app,
                SOURCE_PICO_DIAG_DUMP,
                &port_name,
                base_addr,
                &bytes,
            );
        }
    }
    let _ = app.emit(
        EVENT_PICO_SERIAL_LOG,
        ReactiveSerialEventDto {
            id: format!("rx-{}", epoch_millis_now()),
            timestamp: format_utc_hms(),
            source: "PICO".to_string(),
            level: if result.success { "rx" } else { "error" }.to_string(),
            message: result.summary.clone(),
        },
    );

    if STATUS_REFRESH_COMMANDS.contains(&result.command_id.as_str()) {
        let status_backend = backend.clone();
        let status_port = port_name.clone();
        if let Ok(Ok(mut status)) = tauri::async_runtime::spawn_blocking(move || {
            crate::pico::pico_get_device_status_dto(&status_backend, status_port, None)
        })
        .await
        {
            if let Some(diag_vdd) = result.vdd_volts
                && status.vdd_volts <= VDD_ZERO_EPSILON_VOLTS
                && diag_vdd > VDD_ZERO_EPSILON_VOLTS
                && status.rail.nsw5v_high != Some(false)
                && status.rail.fault_latch != Some(true)
            {
                status.vdd_volts = diag_vdd;
                status.target_powered =
                    (VDD_TARGET_MIN_VOLTS..VDD_TARGET_FLOATING_CEIL_VOLTS).contains(&diag_vdd);
                if status.target_powered && status.core_state == "RESET" {
                    status.core_state = "RUNNING".to_string();
                }
            }
            let _ = app.emit(EVENT_PICO_TELEMETRY, &status);
        }
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::validate_and_authorize_diagnostic_command;
    use crate::commands::hardware_diag::{
        RequestOperationNonceDto, issue_operation_nonce_with_state,
    };
    use crate::state::PanadigaBackendState;
    use panadiga_core::bench::{OpKind, canonical_nonce_digest};

    #[test]
    fn pico_execute_diagnostic_enforces_barriers_and_canonical_nonces() {
        let state = PanadigaBackendState::new();
        assert!(
            validate_and_authorize_diagnostic_command(&state, "COM10", "STATUS", None, None)
                .is_ok()
        );
        assert!(
            validate_and_authorize_diagnostic_command(&state, "COM10", "PINCHECK", None, None)
                .is_ok()
        );
        assert!(
            validate_and_authorize_diagnostic_command(
                &state,
                "COM10",
                "DUMP",
                Some("0x807F0000 16"),
                None,
            )
            .is_ok()
        );

        assert!(
            validate_and_authorize_diagnostic_command(
                &state,
                "COM10",
                "DUMP",
                Some("0xC000100C 1"),
                None,
            )
            .is_err()
        );
        assert!(
            validate_and_authorize_diagnostic_command(
                &state,
                "COM10",
                "FAST_WRITE",
                Some("0x80000000 00"),
                None,
            )
            .is_err()
        );

        for (cmd, arg) in [
            ("BOOTSEL", None),
            ("JOB", Some("NVRAM_CLEAN CONFIRM")),
            ("FAST_WRITE", Some("0x843F0100 0000 CONFIRM_UPPER_NOR")),
            ("SURG", Some("ERASE_NVRAM CONFIRM")),
        ] {
            assert!(
                validate_and_authorize_diagnostic_command(&state, "COM10", cmd, arg, None).is_err(),
                "{cmd} without nonce must fail"
            );
        }

        let ch = issue_operation_nonce_with_state(
            &state,
            &RequestOperationNonceDto {
                op_kind: OpKind::NorWrite,
                target: "COM10".to_string(),
                input_sha256: canonical_nonce_digest("pico_diag", "BOOTSEL"),
            },
        )
        .expect("issue nonce");
        assert!(
            validate_and_authorize_diagnostic_command(
                &state,
                "COM10",
                "BOOTSEL",
                None,
                Some(&ch.nonce_id),
            )
            .is_ok()
        );
    }
}
