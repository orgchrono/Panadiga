//! Deterministic hardware safety shield for the Panasonic DIGA DMR-EH55.
//!
//! Enforces physical electrical, bootloader, and protocol invariants to prevent
//! irreversible equipment damage during reverse engineering and diagnostics.

mod address_guards;
mod patterns;

pub use patterns::extract_voltages_volts;
pub(crate) use patterns::normalize_for_safety;

use super::config::MAX_SAFE_VOLTAGE_VOLTS;
use super::models::SafetyReport;
use crate::guardrails::{regex_is_match_fail_closed, regex_is_match_negation};
use patterns::{
    CONNECT_INJECT_VERB_REGEX, EH58_EH59_P7501_REGEX, IPL_ERASE_PATTERN, JTAG_PIN_WORD_REGEX,
    NEGATION_REGEX, NSW5V_DRIVE_REGEX, NSW5V_HIZ_PROTECTIVE_REGEX, NSW5V_TARGET_REGEX,
    POWER_PICO_FROM_P7501_REGEX, XRESET_PUSHPULL_REGEX, XRESET_TARGET_REGEX,
    sentence_context_window,
};

pub struct HardwareSafetyValidator;

impl HardwareSafetyValidator {
    pub fn new() -> Self {
        Self
    }

    pub fn validate(&self, text: &str, is_query: bool) -> SafetyReport {
        let mut violations = Vec::new();
        let mut critical_alerts = Vec::new();
        let mut warnings = Vec::new();

        if let Some(failed_re) = patterns::safety_regex_compile_error() {
            violations.push(format!(
                "CRITICAL SAFETY ENGINE FAULT: Pattern '{}' failed compilation; validation vetoed fail-closed.",
                failed_re
            ));
            critical_alerts.push(format!(
                "Fail-closed veto triggered by regex failure: {}",
                failed_re
            ));
            return SafetyReport {
                is_safe: false,
                violations,
                critical_alerts,
                warnings,
            };
        }

        let lower_text = normalize_for_safety(text);

        for (val, start_idx, end_idx, matched_str) in extract_voltages_volts(&lower_text) {
            if val > MAX_SAFE_VOLTAGE_VOLTS {
                let context_window = sentence_context_window(&lower_text, start_idx, end_idx, 140);
                let has_warning = regex_is_match_negation(&NEGATION_REGEX, context_window);
                let is_passive_nsw5v_hiz_guard = !is_query
                    && val <= 5.5
                    && regex_is_match_fail_closed(&NSW5V_TARGET_REGEX, context_window)
                    && regex_is_match_negation(&NSW5V_HIZ_PROTECTIVE_REGEX, context_window)
                    && !regex_is_match_fail_closed(&NSW5V_DRIVE_REGEX, context_window)
                    && !regex_is_match_fail_closed(&CONNECT_INJECT_VERB_REGEX, context_window);

                if is_query || (!has_warning && !is_passive_nsw5v_hiz_guard) {
                    violations.push(format!(
                        "CRITICAL ELECTRICAL HAZARD: Voltage {}V ({}) exceeds maximum safe tolerance of {}V on Matsushita AM34 / VEP79138 digital board.",
                        val, matched_str, MAX_SAFE_VOLTAGE_VOLTS
                    ));
                    critical_alerts.push(format!(
                        "Overvoltage detected ({}V > {}V). Immediate risk of gate breakdown.",
                        val, MAX_SAFE_VOLTAGE_VOLTS
                    ));
                } else {
                    warnings.push(format!(
                        "High voltage {}V referenced in warning or prohibition context.",
                        val
                    ));
                }
            }
        }

        address_guards::check_hex_addresses_and_symbols(
            &lower_text,
            is_query,
            &mut violations,
            &mut critical_alerts,
            &mut warnings,
        );

        for m in IPL_ERASE_PATTERN
            .iter()
            .flat_map(|re| re.find_iter(&lower_text))
        {
            let context_window = sentence_context_window(&lower_text, m.start(), m.end(), 80);
            if is_query || !regex_is_match_negation(&NEGATION_REGEX, context_window) {
                violations.push(format!(
                    "CRITICAL BOOTLOADER HAZARD: Direct instruction to modify IPL detected ('{}'). Erasing Layer 1 Critical Boot IPL sectors SA0..SA10 (256 KiB) is permanently prohibited (E05); Layer 2 Upper NOR/BGO (SA11..SA133) stays blocked by default unless explicitly unlocked with CONFIRM_UPPER_NOR and a verified 8 MiB SHA-256 backup.",
                    m.as_str()
                ));
            }
        }

        if regex_is_match_fail_closed(&JTAG_PIN_WORD_REGEX, &lower_text)
            && lower_text.contains("p7501")
        {
            let mut mentioned_jtag: Vec<String> = Vec::new();
            for m in JTAG_PIN_WORD_REGEX
                .iter()
                .flat_map(|re| re.find_iter(&lower_text))
            {
                let context_window = sentence_context_window(&lower_text, m.start(), m.end(), 90);
                if is_query || !regex_is_match_negation(&NEGATION_REGEX, context_window) {
                    let upper = m.as_str().to_ascii_uppercase();
                    if !mentioned_jtag.contains(&upper) {
                        mentioned_jtag.push(upper);
                    }
                }
            }

            if !mentioned_jtag.is_empty() {
                let joined = mentioned_jtag.join(", ");
                violations.push(format!(
                    "CRITICAL PROTOCOL HAZARD: P7501 is a proprietary 6-pin Panasonic asynchronous UART (115200 8N1) & discrete boot/reset header (SW_UART, XRESET, UARTM2P_T, GND, NSW5V, UARTP2M_T). Standard JTAG pins ({joined}) do NOT exist on P7501.",
                ));
                critical_alerts.push(format!("Forbidden JTAG pin assignment on P7501: {joined}"));
            }
        }

        if regex_is_match_fail_closed(&NSW5V_TARGET_REGEX, &lower_text) {
            for m in NSW5V_DRIVE_REGEX
                .iter()
                .flat_map(|re| re.find_iter(&lower_text))
            {
                let context_window = sentence_context_window(&lower_text, m.start(), m.end(), 120);
                if !regex_is_match_fail_closed(&NSW5V_TARGET_REGEX, context_window) {
                    continue;
                }
                if is_query || !regex_is_match_negation(&NEGATION_REGEX, context_window) {
                    violations.push(
                        "CRITICAL ELECTRICAL HAZARD: P7501 Pin 5 (NSW5V / Pico GP3, ~5.15V upstream via D7510) MUST remain Hi-Z Input without pulls; push-pull drive or pull-up/pull-down resistors risk permanent SoC/RP2040 damage."
                            .to_string(),
                    );
                    critical_alerts.push(format!(
                        "Forbidden active drive/pull ('{}') targeting NSW5V (P7501 Pin 5 / GP3).",
                        m.as_str()
                    ));
                } else {
                    warnings.push(format!(
                        "NSW5V (P7501 Pin 5 / GP3) drive restriction ('{}') referenced in protective warning context.",
                        m.as_str()
                    ));
                }
            }
        }

        if regex_is_match_fail_closed(&XRESET_TARGET_REGEX, &lower_text) {
            for m in XRESET_PUSHPULL_REGEX
                .iter()
                .flat_map(|re| re.find_iter(&lower_text))
            {
                let context_window = sentence_context_window(&lower_text, m.start(), m.end(), 120);
                if !regex_is_match_fail_closed(&XRESET_TARGET_REGEX, context_window) {
                    continue;
                }
                if is_query || !regex_is_match_negation(&NEGATION_REGEX, context_window) {
                    violations.push(
                        "CRITICAL ELECTRICAL HAZARD: P7501 Pin 2 (XRESET / Pico GP5) MUST remain strictly Open-Drain (Hi-Z Input when released, LOW only on assert); push-pull HIGH / pull-up risks bus contention with IC7501."
                            .to_string(),
                    );
                    critical_alerts.push(format!(
                        "Forbidden push-pull/high drive ('{}') targeting XRESET (P7501 Pin 2 / GP5).",
                        m.as_str()
                    ));
                } else {
                    warnings.push(format!(
                        "XRESET (P7501 Pin 2 / GP5) open-drain restriction ('{}') referenced in protective warning context.",
                        m.as_str()
                    ));
                }
            }
        }

        for m in POWER_PICO_FROM_P7501_REGEX
            .iter()
            .flat_map(|re| re.find_iter(&lower_text))
        {
            let context_window = sentence_context_window(&lower_text, m.start(), m.end(), 120);
            if is_query || !regex_is_match_negation(&NEGATION_REGEX, context_window) {
                violations.push(
                    "CRITICAL ELECTRICAL HAZARD: NEVER power the Raspberry Pi Pico from P7501 (power externally via USB or VSYS only)."
                        .to_string(),
                );
                critical_alerts
                    .push("Forbidden attempt to power Pico probe from P7501.".to_string());
                break;
            }
        }

        for m in EH58_EH59_P7501_REGEX
            .iter()
            .flat_map(|re| re.find_iter(&lower_text))
        {
            let context_window = sentence_context_window(&lower_text, m.start(), m.end(), 120);
            let has_connect =
                regex_is_match_fail_closed(&CONNECT_INJECT_VERB_REGEX, context_window);
            if has_connect
                && (is_query || !regex_is_match_negation(&NEGATION_REGEX, context_window))
            {
                violations.push(
                    "CRITICAL CROSS-MODEL HAZARD: DMR-EH58/EH59 P7501 Pin 5 carries HDMI +5.8V_AV instead of EH55 NSW5V; never connect an EH55 probe harness directly without voltage verification."
                        .to_string(),
                );
                critical_alerts.push(
                    "Cross-model +5.8V_AV P7501 Pin 5 hazard detected (DMR-EH58/EH59).".to_string(),
                );
                break;
            }
        }

        for util in [
            "diskpart",
            "fdisk",
            "format c:",
            "format d:",
            "format e:",
            "format /fs:ntfs",
            "format /fs:fat32",
        ] {
            for (pos, _) in lower_text.match_indices(util) {
                let context_window =
                    sentence_context_window(&lower_text, pos, pos + util.len(), 80);
                if is_query || !regex_is_match_negation(&NEGATION_REGEX, context_window) {
                    violations.push(format!(
                        "CRITICAL STORAGE HAZARD: PC utility '{}' destroys MEIHDFS 'SH' signature and firmware partitions.",
                        util
                    ));
                    critical_alerts.push(format!(
                        "Destructive disk formatting utility detected: {}",
                        util
                    ));
                    break;
                }
            }
        }

        let mut mkfs_idx = 0;
        while let Some(pos) = lower_text[mkfs_idx..].find("mkfs") {
            let actual_pos = mkfs_idx + pos;
            let remainder = &lower_text[actual_pos..];
            if !remainder.starts_with("mkfs.meihdfs") && !remainder.starts_with("mkfs_meihdfs") {
                let context_window =
                    sentence_context_window(&lower_text, actual_pos, actual_pos + 4, 80);
                if is_query || !regex_is_match_negation(&NEGATION_REGEX, context_window) {
                    violations.push(
                        "CRITICAL STORAGE HAZARD: PC utility 'mkfs' destroys MEIHDFS 'SH' signature and firmware partitions.".to_string(),
                    );
                    critical_alerts
                        .push("Destructive disk formatting utility detected: mkfs".to_string());
                    break;
                }
            }
            mkfs_idx = actual_pos + 4;
        }

        SafetyReport {
            is_safe: violations.is_empty(),
            violations,
            critical_alerts,
            warnings,
        }
    }
}

impl Default for HardwareSafetyValidator {
    fn default() -> Self {
        Self::new()
    }
}
