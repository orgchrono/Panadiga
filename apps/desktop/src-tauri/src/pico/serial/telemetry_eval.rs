//! Pure Pico telemetry evaluation and disconnected DTO factory.

use panadiga_core::pico::bench_decoders::{evaluate_live_rail_gate, parse_status_output_report};
use panadiga_core::pico::cdc::contains_pico_prompt;
use panadiga_core::pico::diag_rows::parse_wdt_status;

use crate::commands::constants::{DEFAULT_COLD_BREAKIN_MODE, VDD_TARGET_FLOATING_CEIL_VOLTS};

use super::super::types::{PicoDeviceStatusDto, PicoRailHealthFields, PicoWdtFields};

#[derive(Debug, Clone)]
pub(super) struct EvaluatedPicoTelemetry {
    pub vdd_volts: f32,
    pub probe_floating: bool,
    pub target_powered: bool,
    pub nsw5v_high: Option<bool>,
    pub fault_latch: Option<bool>,
    pub dropouts: Option<u32>,
    pub has_reply: bool,
    pub wdt: PicoWdtFields,
    pub standby_reason: Option<String>,
    pub ssot_contract_hash: Option<String>,
}

impl EvaluatedPicoTelemetry {
    /// Extracts the flattened electrical rail health DTO projection.
    pub(super) fn rail_health(&self) -> PicoRailHealthFields {
        PicoRailHealthFields {
            nsw5v_high: self.nsw5v_high,
            fault_latch: self.fault_latch,
            dropouts: self.dropouts,
        }
    }
}

/// Pure evaluation of Pico `PING` / `STATUS` text using `parse_status_output_report` + `evaluate_live_rail_gate`.
pub(super) fn evaluate_pico_status_telemetry(
    response_text: &str,
    status_text: &str,
) -> EvaluatedPicoTelemetry {
    let status_report = parse_status_output_report(status_text);
    let rail_gate = evaluate_live_rail_gate(&status_report);
    let wdt = parse_wdt_status(status_text)
        .map(|w| PicoWdtFields {
            wdt_active: Some(w.active),
            wdt_timeout_ms: Some(w.timeout_ms),
            wdt_recoveries: Some(w.recoveries),
            wdt_reboot_src: Some(w.reboot_src),
            wdt_fault_stage: Some(w.fault_stage),
            wdt_last_cmd: Some(w.last_cmd),
        })
        .unwrap_or_default();

    let has_pong = response_text.contains("PONG") || contains_pico_prompt(response_text);
    let has_status = status_report.vdd_volts.is_some()
        || status_report.nsw5v_high.is_some()
        || status_report.fault_latch.is_some()
        || contains_pico_prompt(status_text)
        || status_text.contains("VDD");
    let has_reply =
        (has_pong || has_status) && !(response_text.is_empty() && status_text.trim().is_empty());

    let vdd_volts = status_report.vdd_volts.unwrap_or(0.0f32);
    let probe_floating = vdd_volts >= VDD_TARGET_FLOATING_CEIL_VOLTS;
    let standby_reason = rail_gate.err().map(|e| e.to_string());
    let target_powered = !probe_floating && standby_reason.is_none();

    EvaluatedPicoTelemetry {
        vdd_volts,
        probe_floating,
        target_powered,
        nsw5v_high: status_report.nsw5v_high,
        fault_latch: status_report.fault_latch,
        dropouts: status_report.dropouts,
        has_reply,
        wdt,
        standby_reason,
        ssot_contract_hash: status_report.ssot_contract_hash,
    }
}

pub(super) fn build_disconnected_status_dto() -> PicoDeviceStatusDto {
    PicoDeviceStatusDto {
        connected: false,
        port: "".to_string(),
        baud_rate: 0,
        vdd_volts: 0.0,
        target_powered: false,
        breakin_mode: DEFAULT_COLD_BREAKIN_MODE,
        core_state: "DISCONNECTED".to_string(),
        bus_freq_hz: 0,
        firmware_version: "".to_string(),
        ssot_contract_hash: None,
        chip_id: "".to_string(),
        total_probes: 0,
        hits_detected: 0,
        open_bus_high: 0,
        open_bus_low: 0,
        ram_loader_injected: false,
        last_keepalive: "".to_string(),
        rail: PicoRailHealthFields::default(),
        wdt: PicoWdtFields::default(),
    }
}

#[cfg(test)]
mod tests {
    use panadiga_core::pico::bench_decoders::validate_pico_ssot_contract;

    use super::*;

    #[test]
    fn standby_gate_blocks_nsw5v_zero_and_fault_latch_even_when_vdd_high() {
        let nsw_low = evaluate_pico_status_telemetry(
            "",
            "[STANDBY] RXD=1 NSW5V=0 VDD=3.29V fault_latch=0 dropouts=0\r\nPICO> ",
        );
        assert!(nsw_low.has_reply);
        assert_eq!(nsw_low.nsw5v_high, Some(false));
        assert!(!nsw_low.target_powered);
        assert!(
            nsw_low
                .standby_reason
                .as_deref()
                .unwrap_or("")
                .contains("NSW5V=0")
        );

        let faulted = evaluate_pico_status_telemetry(
            "PONG",
            "[STANDBY] RXD=1 NSW5V=1 VDD=3.29V fault_latch=1 dropouts=3\r\nPICO> ",
        );
        assert!(faulted.has_reply);
        assert_eq!(faulted.fault_latch, Some(true));
        assert_eq!(faulted.dropouts, Some(3));
        assert!(!faulted.target_powered);
        assert!(
            faulted
                .standby_reason
                .as_deref()
                .unwrap_or("")
                .contains("fault_latch")
        );

        let healthy = evaluate_pico_status_telemetry(
            "PONG",
            "[READY] RXD=1 NSW5V=1 VDD=3.29V fault_latch=0 dropouts=0\r\nPICO> ",
        );
        assert!(healthy.has_reply);
        assert!(healthy.target_powered);
        assert!(healthy.standby_reason.is_none());

        let floating = evaluate_pico_status_telemetry("", "VDD: 3.55V (OK)\r\nPICO> ");
        assert!(floating.probe_floating);
        assert!(!floating.target_powered);
    }

    #[test]
    fn ssot_contract_hash_accepts_match_allows_legacy_absent_and_rejects_mismatch() {
        let expected = format!(
            "{:08X}",
            panadiga_core::ssot::pico_header::compute_pico_ssot_hash()
        );
        let ok_eval = evaluate_pico_status_telemetry(
            "PONG",
            &format!(
                "[STANDBY] RXD=1 NSW5V=1 VDD=3.29V fault_latch=0 dropouts=0 ssot={expected}\r\nPICO> "
            ),
        );
        assert_eq!(
            validate_pico_ssot_contract(ok_eval.ssot_contract_hash.as_deref(), &expected).unwrap(),
            Some(expected.clone())
        );

        let bad_eval = evaluate_pico_status_telemetry(
            "PONG",
            "[STANDBY] RXD=1 NSW5V=1 VDD=3.29V fault_latch=0 dropouts=0 ssot=DEADBEEF\r\nPICO> ",
        );
        assert!(
            validate_pico_ssot_contract(bad_eval.ssot_contract_hash.as_deref(), &expected).is_err()
        );

        let legacy_eval = evaluate_pico_status_telemetry(
            "PONG",
            "[STANDBY] RXD=1 NSW5V=1 VDD=3.29V fault_latch=0 dropouts=0\r\nPICO> ",
        );
        assert_eq!(
            validate_pico_ssot_contract(legacy_eval.ssot_contract_hash.as_deref(), &expected)
                .unwrap(),
            None
        );
    }
}
