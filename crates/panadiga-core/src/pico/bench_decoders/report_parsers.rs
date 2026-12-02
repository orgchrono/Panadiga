//! Report parsers and mandatory live-rail standby gate for `STATUS`, `PINCHECK`, `BUSDIAG`, `PIOLOGIC`, `PANARSP`.

use anyhow::{Result, bail};

use super::super::cdc::parse_vdd_reply;
use super::super::diag_rows::{parse_pincheck_rows, parse_voltage_cell};
use super::types::{
    BenchStatusReport, BusDiagBenchReport, PanarspBenchReport, PinCheckBenchRow,
    PiologicBenchReport,
};

const LIVE_RAIL_MIN_VOLTS: f32 = 2.50;
const LIVE_RAIL_MAX_VOLTS: f32 = 3.60;

fn extract_kv_token<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let prefix = format!("{key}=");
    text.split_whitespace().find_map(|tok| {
        tok.trim_matches(|c: char| matches!(c, ',' | ';' | '(' | ')' | '[' | ']'))
            .strip_prefix(&prefix)
    })
}

fn parse_bool_bit_kv(text: &str, key: &str) -> Option<bool> {
    match extract_kv_token(text, key)? {
        "1" | "YES" | "TRUE" | "yes" | "true" => Some(true),
        "0" | "NO" | "FALSE" | "no" | "false" => Some(false),
        _ => None,
    }
}

fn normalize_ssot_token(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed)
        .trim();
    if stripped.is_empty() {
        return None;
    }
    Some(stripped.to_ascii_uppercase())
}

/// Validates an observed Pico `ssot=` hash against the expected host `PICOFW_SSOT_HASH_STR`.
///
/// Missing/empty hashes return `Ok(None)` for legacy banner compatibility, while any present
/// hash that diverges fails closed with an explicit mismatch error.
pub fn validate_pico_ssot_contract(
    observed: Option<&str>,
    expected_hex: &str,
) -> Result<Option<String>> {
    let Some(norm_observed) = observed.and_then(normalize_ssot_token) else {
        return Ok(None);
    };
    let norm_expected = normalize_ssot_token(expected_hex)
        .ok_or_else(|| anyhow::anyhow!("Expected Pico SSOT contract hash is empty"))?;
    if !norm_observed.eq_ignore_ascii_case(&norm_expected) {
        bail!(
            "SSOT_CONTRACT_HASH mismatch: Pico reported '{norm_observed}', expected '{norm_expected}'"
        );
    }
    Ok(Some(norm_expected))
}

/// Parses `STATUS` or `VDD` output into voltage, rail state, NSW5V, fault latch, and sticky-LOW detection.
pub fn parse_status_output_report(text: &str) -> BenchStatusReport {
    let vdd_volts = parse_vdd_reply(text);
    let nsw5v_high = parse_bool_bit_kv(text, "NSW5V");
    let fault_latch = parse_bool_bit_kv(text, "fault_latch");
    let dropouts = extract_kv_token(text, "dropouts")
        .or_else(|| extract_kv_token(text, "NSW5V_DROPS"))
        .and_then(|v| v.parse::<u32>().ok());
    let ssot_contract_hash = extract_kv_token(text, "ssot").and_then(normalize_ssot_token);
    let explicit_status = text
        .split("VDD:")
        .nth(1)
        .and_then(|after| after.split_once('('))
        .and_then(|(_, rhs)| rhs.split_once(')'))
        .map(|(st, _)| st.trim().to_ascii_uppercase())
        .filter(|st| !st.is_empty());
    let vdd_finite = vdd_volts.filter(|v| v.is_finite());
    let gp26_sticky_low_suspected = vdd_finite.is_some_and(|v| v <= 0.10);
    let vdd_status = explicit_status.unwrap_or_else(|| {
        if fault_latch == Some(true) || nsw5v_high == Some(false) {
            "STANDBY_OR_FAULT".to_string()
        } else if vdd_finite.is_some_and(|v| v > LIVE_RAIL_MAX_VOLTS) {
            "OVERVOLTAGE".to_string()
        } else if vdd_finite.is_some_and(|v| {
            !gp26_sticky_low_suspected && (LIVE_RAIL_MIN_VOLTS..=LIVE_RAIL_MAX_VOLTS).contains(&v)
        }) {
            "OK".to_string()
        } else if vdd_volts.is_some() {
            if vdd_finite.is_none() {
                "INVALID_NON_FINITE".to_string()
            } else {
                "LOW".to_string()
            }
        } else {
            "UNKNOWN".to_string()
        }
    });
    BenchStatusReport {
        vdd_volts,
        vdd_status,
        gp26_sticky_low_suspected,
        nsw5v_high,
        fault_latch,
        dropouts,
        ssot_contract_hash,
        raw_text: text.to_string(),
    }
}

/// Enforces the mandatory Standby / NSW5V / Fault-Latch Gate before any active `P7501` probe.
pub fn evaluate_live_rail_gate(status: &BenchStatusReport) -> Result<()> {
    if status.nsw5v_high == Some(false) {
        bail!(
            "STANDBY_GATE_STOP: NSW5V=0 (target unpowered or in STANDBY P-OFF; raw={:?})",
            status.raw_text.trim()
        );
    }
    if status.fault_latch == Some(true) {
        bail!(
            "STANDBY_GATE_STOP: fault_latch=1 (dropouts={:?}; run FAULTACK after stabilizing power; raw={:?})",
            status.dropouts,
            status.raw_text.trim()
        );
    }
    if status.gp26_sticky_low_suspected
        || status.raw_text.to_ascii_uppercase().contains("GP26 STICKY")
    {
        bail!(
            "STANDBY_GATE_STOP: GP26 sticky-LOW suspected (VDD={:?}, raw={:?})",
            status.vdd_volts,
            status.raw_text.trim()
        );
    }
    let valid_rail = status
        .vdd_volts
        .is_some_and(|v| v.is_finite() && (LIVE_RAIL_MIN_VOLTS..=LIVE_RAIL_MAX_VOLTS).contains(&v));
    if status.vdd_status != "OK" || !valid_rail {
        bail!(
            "STANDBY_GATE_STOP: Unsafe target VDD in Pico STATUS (expected OK within {LIVE_RAIL_MIN_VOLTS:.2}V..={LIVE_RAIL_MAX_VOLTS:.2}V, got {:?} {}): {:?}",
            status.vdd_volts,
            status.vdd_status,
            status.raw_text.trim()
        );
    }
    Ok(())
}

/// Converts `diag_rows::parse_pincheck_rows` into numeric voltage matrix rows.
pub fn parse_pincheck_report(text: &str) -> Vec<PinCheckBenchRow> {
    let (rows, _) = parse_pincheck_rows(text);
    rows.into_iter()
        .map(|r| PinCheckBenchRow {
            pin_label: r.pin_label,
            hiz_volts: parse_voltage_cell(&r.hiz),
            pull_down_volts: parse_voltage_cell(&r.pull_down),
            pull_up_volts: parse_voltage_cell(&r.pull_up),
            electrical_state: r.state,
        })
        .collect()
}

fn extract_leading_u32(slice: &str) -> Option<u32> {
    let digits: String = slice
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse::<u32>().ok()
}

fn extract_gpio_transitions(text: &str, gpio: &str) -> Option<u32> {
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with(gpio)
            && let Some((_, rhs)) = trimmed.split_once(':')
            && let Some((left, _)) = rhs.split_once("trans")
        {
            return extract_leading_u32(left);
        }
    }
    None
}

/// Extracts GP2/GP3/GP4 transition counts and `XRESET` rise time from `BUSDIAG` output.
pub fn parse_busdiag_report(text: &str) -> BusDiagBenchReport {
    let gp2 = extract_gpio_transitions(text, "GP2");
    let gp3 = extract_gpio_transitions(text, "GP3");
    let gp4 = extract_gpio_transitions(text, "GP4");
    let (_, rise_str) = parse_pincheck_rows(text);
    let xreset_rise_us = rise_str.as_deref().and_then(extract_leading_u32);
    let gp2_sole_active_tx =
        gp2.is_some_and(|n| n > 0) && gp3.unwrap_or(0) == 0 && gp4.unwrap_or(0) == 0;
    BusDiagBenchReport {
        gp2_transitions: gp2,
        gp3_transitions: gp3,
        gp4_transitions: gp4,
        xreset_rise_us,
        gp2_sole_active_tx,
    }
}

fn find_marker_u32(text: &str, marker: &str) -> Option<u32> {
    text.split(marker).nth(1).and_then(extract_leading_u32)
}

/// Decodes 4-channel `PIOLOGIC` timing and `NSW5V` safety edge counts.
pub fn parse_piologic_report(text: &str) -> PiologicBenchReport {
    let upper = text.to_ascii_uppercase();
    let nsw5v_transitions = text
        .lines()
        .find(|l| l.contains("NSW5V") && l.contains("Transitions="))
        .and_then(|l| find_marker_u32(l, "Transitions="));
    let min_tx_to_rx_us = find_marker_u32(text, "min=");
    let max_tx_to_rx_us = text
        .split("turnaround:")
        .nth(1)
        .and_then(|rhs| find_marker_u32(rhs, "max="));
    PiologicBenchReport {
        fifo_stall: upper.contains("FIFO_STALL=YES"),
        timing_skew: upper.contains("TIMING_SKEW"),
        edges_count: find_marker_u32(text, "edges=").unwrap_or(0),
        edges_truncated: text.contains("(TRUNCATED)"),
        span_us: find_marker_u32(text, "span="),
        nsw5v_transitions,
        reset_to_first_rxd_us: find_marker_u32(text, "first_RXD_fall:"),
        min_tx_to_rx_us,
        max_tx_to_rx_us,
    }
}

fn extract_token_after<'a>(text: &'a str, marker: &str) -> Option<&'a str> {
    text.split(marker).nth(1)?.split_whitespace().next()
}

/// Decodes `PANARSP` RX byte count, frame verification flags, and `PayloadHex`.
pub fn parse_panarsp_report(text: &str) -> PanarspBenchReport {
    let rx_bytes = find_marker_u32(text, "rx=");
    let rsp_status = extract_token_after(text, "rsp=")
        .map(|s| s.trim_end_matches([',', ')']).to_ascii_uppercase())
        .unwrap_or_else(|| "UNKNOWN".to_string());
    let fifo_overflow = text.to_ascii_uppercase().contains("FIFO_OVF=YES");
    let frame_line = text
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("[PANARSP]") && l.contains("Frame:"));
    let ack_plus = frame_line.is_some_and(|l| l.contains("ack=+"));
    let nak_minus = frame_line.is_some_and(|l| l.contains("nak=-"));
    let nak_0x15 = frame_line.is_some_and(|l| l.to_ascii_lowercase().contains("nak0x15=yes"));
    let payload = frame_line.and_then(|l| {
        let (_, rhs) = l.split_once("payload=\"")?;
        let (inner, _) = rhs.split_once('"')?;
        Some(inner.to_string())
    });
    let checksum_ok = payload.as_ref().map(|_| text.contains("(VALID)"));
    let payload_hex = text
        .lines()
        .map(str::trim)
        .find_map(|l| l.strip_prefix("[PANARSP] PayloadHex:"))
        .map(|s| s.trim().to_string());
    PanarspBenchReport {
        rx_bytes,
        ack_plus,
        nak_minus,
        nak_0x15,
        payload,
        payload_hex,
        checksum_ok,
        rsp_status,
        fifo_overflow,
    }
}
