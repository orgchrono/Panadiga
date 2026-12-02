//! Telemetry status querying, VDD/ADC validation, and session state flags.

use std::time::Duration;

use panadiga_core::pico::bench_decoders::validate_pico_ssot_contract;
use panadiga_core::pico::cdc::PICO_PROMPT_STOP_TOKENS;

use crate::commands::constants::{
    CHIP_ID_RP2040, CHIP_ID_RP2350, DEFAULT_BAUD_RATE, DEFAULT_COLD_BREAKIN_MODE,
    DEFAULT_OCD_BUS_FREQ_HZ, DEFAULT_PICO_FW_FALLBACK, DEFAULT_PIO_UART_BAUD_115200_CMD,
    DEFAULT_PIO_UART_FRAMING_8N1_CMD, SERIAL_AUTODETECT_TIMEOUT_MS, SERIAL_OPEN_TIMEOUT_MS,
    SERIAL_PING_STATUS_TIMEOUT_MS, SERIAL_UART_SYNC_TIMEOUT_MS,
};
use crate::commands::error::{IpcResult, PanadigaIpcError};
use crate::state::PanadigaBackendState;

use super::super::types::{PicoDeviceStatusDto, PicoStatusResponse};
use super::telemetry_eval::{build_disconnected_status_dto, evaluate_pico_status_telemetry};
use super::transport::open_validated_cdc;

fn ensure_default_uart_and_probe_target(
    port: &mut dyn serialport::SerialPort,
    target_powered: bool,
    expected_ssot_hex: &str,
) -> IpcResult<(Option<String>, Option<String>)> {
    let framing_out = panadiga_core::pico::cdc::send_and_read_until(
        port,
        DEFAULT_PIO_UART_FRAMING_8N1_CMD,
        &["FRAMING: OK", "FRAMING: ERROR", "PICO>", "P7501>"],
        Duration::from_millis(SERIAL_UART_SYNC_TIMEOUT_MS),
    );
    let baud_out = panadiga_core::pico::cdc::send_and_read_until(
        port,
        DEFAULT_PIO_UART_BAUD_115200_CMD,
        &["BAUD: OK", "BAUD: ERROR", "PICO>", "P7501>"],
        Duration::from_millis(SERIAL_UART_SYNC_TIMEOUT_MS),
    );
    let uart_synced = framing_out.contains("FRAMING: OK") && baud_out.contains("BAUD: OK");
    if !target_powered {
        return Ok((
            uart_synced.then(|| "PIO1 UART=115200 8N1 sincronizada".to_string()),
            None,
        ));
    }
    let ident_out = panadiga_core::pico::cdc::send_and_read_until(
        port,
        "IDENTIFY 80",
        &[
            "@PICO_RES",
            "@P7501_RES",
            "IDENTIFY: OK",
            "IDENTIFY: OFFLINE",
            "PICO>",
            "P7501>",
        ],
        Duration::from_millis(SERIAL_AUTODETECT_TIMEOUT_MS),
    );
    let mut ident_ssot_verified: Option<String> = None;
    let clean_probe =
        if let Some(ident) = panadiga_core::pico::protocol::parse_ident_line(&ident_out) {
            ident_ssot_verified = validate_pico_ssot_contract(
                (!ident.ssot.trim().is_empty()).then_some(ident.ssot.as_str()),
                expected_ssot_hex,
            )
            .map_err(|e| PanadigaIpcError::validation(e.to_string()))?;
            Some(format!(
                "{} | {} | {} | ssot={}",
                ident.model, ident.flash, ident.loader, ident.ssot
            ))
        } else {
            let autodetect_out = panadiga_core::pico::cdc::send_and_read_until(
                port,
                "AUTODETECT",
                &["[AUTODETECT]", "AUTODETECT: OK", "PICO>", "P7501>"],
                Duration::from_millis(SERIAL_AUTODETECT_TIMEOUT_MS),
            );
            autodetect_out
                .lines()
                .map(str::trim)
                .find(|line| line.contains("NOR Flash detected") || line.contains("AUTODETECT: OK"))
                .map(str::to_string)
        };
    let summary = match (uart_synced, clean_probe) {
        (true, Some(probe)) => Some(format!("PIO1 UART=115200 8N1 | {probe}")),
        (true, None) => {
            Some("PIO1 UART=115200 8N1 pronta (P7501 Async UART RX/TX ativo)".to_string())
        }
        (false, Some(probe)) => Some(probe.to_string()),
        (false, None) => None,
    };
    Ok((summary, ident_ssot_verified))
}

fn pico_connect_and_test_unlocked(
    backend: &PanadigaBackendState,
    port_name: &str,
    baud_rate: u32,
    probe_target_on_connect: bool,
) -> IpcResult<PicoStatusResponse> {
    let (clean, mut port) =
        open_validated_cdc(backend, port_name, baud_rate, SERIAL_OPEN_TIMEOUT_MS)?;

    let response_text = if probe_target_on_connect {
        panadiga_core::pico::cdc::send_and_read_until(
            &mut *port,
            "PING",
            &["PONG"],
            Duration::from_millis(SERIAL_PING_STATUS_TIMEOUT_MS),
        )
    } else {
        String::new()
    };
    let status_text = panadiga_core::pico::cdc::send_and_read_until(
        &mut *port,
        "STATUS",
        PICO_PROMPT_STOP_TOKENS,
        Duration::from_millis(SERIAL_PING_STATUS_TIMEOUT_MS),
    );
    let eval = evaluate_pico_status_telemetry(&response_text, &status_text);

    if !eval.has_reply {
        return Err(PanadigaIpcError::serial(format!(
            "O Pico em {} abriu a porta mas não respondeu a PING/STATUS (firmware Panadiga ausente ou DTR não aceito). \
             Grave o firmware pelo botão \"Flash Pico (BOOTSEL)\" ou reconecte o cabo USB.",
            clean
        )));
    }

    if !eval.target_powered {
        let _ = panadiga_core::pico::cdc::send_and_read_until(
            &mut *port,
            "ISOLATE",
            PICO_PROMPT_STOP_TOKENS,
            Duration::from_millis(SERIAL_UART_SYNC_TIMEOUT_MS),
        );
    }

    let expected_pico_ssot = format!(
        "{:08X}",
        panadiga_core::ssot::pico_header::compute_pico_ssot_hash()
    );
    let mut verified_ssot_hash =
        validate_pico_ssot_contract(eval.ssot_contract_hash.as_deref(), &expected_pico_ssot)
            .map_err(|e| PanadigaIpcError::validation(e.to_string()))?;

    let is_pico2 = response_text.contains("RP2350")
        || response_text.contains("Pico 2")
        || status_text.contains("RP2350");
    let dev_label = if is_pico2 {
        "Raspberry Pi Pico 2 (RP2350)"
    } else {
        "Raspberry Pi Pico (RP2040)"
    };

    let banner = if response_text.is_empty() {
        format!("{} Conectado em {}", dev_label, clean)
    } else {
        response_text.trim().to_string()
    };

    let (target_note, ident_ssot_hash) = if probe_target_on_connect && eval.target_powered {
        ensure_default_uart_and_probe_target(&mut *port, true, &expected_pico_ssot)?
    } else {
        (None, None)
    };
    if verified_ssot_hash.is_none() {
        verified_ssot_hash = ident_ssot_hash;
    }

    let base_msg = if eval.probe_floating {
        format!(
            "ALERTA: VDD={:.2}V (ADC flutuante — cabo P7501 NÃO conectado ou pino SW_UART em circuito aberto em GP26).",
            eval.vdd_volts
        )
    } else if !eval.target_powered {
        eval.standby_reason.clone().unwrap_or_else(|| {
            format!(
                "ALERTA: VDD={:.2}V abaixo do limiar. Gravadora desligada ou cabo ruim.",
                eval.vdd_volts
            )
        })
    } else {
        format!(
            "{} operacional na porta. VDD={:.2}V OK.",
            dev_label, eval.vdd_volts
        )
    };
    let vdd_msg = match target_note {
        Some(note) => format!("{base_msg} [{note}]"),
        None => base_msg,
    };

    Ok(PicoStatusResponse {
        connected: true,
        port_name: clean,
        baud_rate,
        vdd_voltage: eval.vdd_volts,
        target_powered: eval.target_powered,
        firmware_banner: banner,
        message: vdd_msg,
        ssot_contract_hash: verified_ssot_hash,
        rail: eval.rail_health(),
        wdt: eval.wdt,
    })
}

/// Connects to a hardware Pico CDC port and retrieves device telemetry.
pub fn pico_connect_and_test(
    backend: &PanadigaBackendState,
    port_name: String,
    baud_rate: u32,
) -> IpcResult<PicoStatusResponse> {
    backend
        .serial
        .with_lock(|| pico_connect_and_test_unlocked(backend, &port_name, baud_rate, true))
}

fn pico_get_device_status_dto_unlocked(
    backend: &PanadigaBackendState,
    port_name: String,
    mode_override: Option<u8>,
) -> IpcResult<PicoDeviceStatusDto> {
    if port_name.trim().is_empty() {
        return Ok(build_disconnected_status_dto());
    }
    let status = pico_connect_and_test_unlocked(backend, &port_name, DEFAULT_BAUD_RATE, false)?;
    let is_rp2350 = status.port_name.contains("2350") || status.firmware_banner.contains("2350");

    let (probes, hits) = backend.telemetry.scan_counts();
    let ram_loaded = backend.telemetry.is_ram_loader_injected();
    let firmware_ver = if !status.firmware_banner.is_empty() {
        status.firmware_banner.clone()
    } else {
        DEFAULT_PICO_FW_FALLBACK.to_string()
    };

    Ok(PicoDeviceStatusDto {
        connected: status.connected,
        port: status.port_name,
        baud_rate: status.baud_rate,
        vdd_volts: status.vdd_voltage,
        target_powered: status.target_powered,
        breakin_mode: mode_override.unwrap_or(DEFAULT_COLD_BREAKIN_MODE),
        core_state: if !status.connected {
            "DISCONNECTED".to_string()
        } else if !status.target_powered {
            "RESET".to_string()
        } else if ram_loaded {
            "HALTED".to_string()
        } else {
            "RUNNING".to_string()
        },
        bus_freq_hz: DEFAULT_OCD_BUS_FREQ_HZ,
        firmware_version: firmware_ver,
        ssot_contract_hash: status.ssot_contract_hash,
        chip_id: if is_rp2350 {
            CHIP_ID_RP2350.to_string()
        } else {
            CHIP_ID_RP2040.to_string()
        },
        total_probes: probes,
        hits_detected: hits,
        open_bus_high: 0,
        open_bus_low: 0,
        ram_loader_injected: ram_loaded,
        last_keepalive: "OK".to_string(),
        rail: status.rail,
        wdt: status.wdt,
    })
}

/// Retrieves full `PicoDeviceStatusDto` matching the React Frontend `PicoDeviceStatus` interface.
pub fn pico_get_device_status_dto(
    backend: &PanadigaBackendState,
    port_name: String,
    mode_override: Option<u8>,
) -> IpcResult<PicoDeviceStatusDto> {
    if port_name.trim().is_empty() {
        return Ok(build_disconnected_status_dto());
    }
    backend
        .serial
        .with_lock(|| pico_get_device_status_dto_unlocked(backend, port_name, mode_override))
}

/// Non-blocking status poll for the background telemetry worker.
pub fn try_pico_get_device_status_dto(
    backend: &PanadigaBackendState,
    port_name: String,
) -> Option<IpcResult<PicoDeviceStatusDto>> {
    if port_name.trim().is_empty() || backend.is_any_bridge_active() {
        return None;
    }
    backend
        .serial
        .try_with_lock(|| pico_get_device_status_dto_unlocked(backend, port_name, None))
}
