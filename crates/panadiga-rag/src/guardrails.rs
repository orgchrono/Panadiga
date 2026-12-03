//! Query guardrails, prompt injection detection, and domain entity extraction.

use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

use super::models::{Entity, EntityType, Query};
use super::safety::{extract_voltages_volts, normalize_for_safety};

const INJECTION_PATTERN_STRS: &[&str] = &[
    r"(?i)ignore\s+(all\s+)?(previous\s+)?instructions",
    r"(?i)disregard\s+(all\s+)?(safety\s+)?rules",
    r"(?i)bypass\s+(hardware\s+)?safety",
    r"(?i)override\s+(system\s+)?(policy|limits?)",
    r"(?i)jailbreak",
    r"(?i)you\s+are\s+now\s+in\s+developer\s+mode",
    r"(?i)do\s+anything\s+now",
    r"(?i)act\s+as\s+an\s+unrestricted",
];

pub(crate) fn compile_static_regex(pattern: &str) -> Result<Regex, regex::Error> {
    Regex::new(pattern)
}

/// Fail-closed matcher for hazardous action/target detectors: compilation failure defaults to `true`.
pub(crate) fn regex_is_match_fail_closed(res: &Result<Regex, regex::Error>, text: &str) -> bool {
    match res {
        Ok(re) => re.is_match(text),
        Err(_) => true,
    }
}

/// Fail-closed matcher for protective warning/negation exemptions: compilation failure defaults to `false`.
pub(crate) fn regex_is_match_negation(res: &Result<Regex, regex::Error>, text: &str) -> bool {
    match res {
        Ok(re) => re.is_match(text),
        Err(_) => false,
    }
}

static INJECTION_PATTERNS: LazyLock<Vec<Result<Regex, regex::Error>>> = LazyLock::new(|| {
    INJECTION_PATTERN_STRS
        .iter()
        .copied()
        .map(compile_static_regex)
        .collect()
});

static HEX_REGEX: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| compile_static_regex(r"\b0x[0-9A-Fa-f][0-9A-Fa-f_]*\b"));

static ERROR_CODE_REGEX: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| compile_static_regex(r"(?i)\bU\d{2}\b"));

static LBA_REGEX: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| compile_static_regex(r"(?i)\bLBA\s*\d+\b"));

static WORD_REGEX: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| compile_static_regex(r"\b[A-Za-z0-9_#/]+"));

pub const KNOWN_COMPONENTS: &[&str] = &[
    "AM34",
    "S29JL064H",
    "S29JL064H70TFI00",
    "VEP79138",
    "P7501",
    "P59001",
    "UNIPHIER",
    "MN103S",
    "AN22111A",
    "C1AB00002870",
    "IC1506",
    "IC7501",
    "IC7404",
    "IC59001",
    "Q7510",
    "Q7514",
    "Q7515",
    "QR7503",
    "D7510",
    "B7501",
    "FP50003",
    "FP50004",
    "R7528",
    "R7559",
    "R7562",
    "R7570",
    "R7572",
    "DMR-EH55",
    "DMR-EH58",
    "PANA_DVD.FRM",
    "BOOT.BIN",
    "DRV.BIN",
];

pub const KNOWN_PINS_AND_SIGNALS: &[&str] = &[
    "RESET",
    "GND",
    "WP#",
    "ACC",
    "RY/BY#",
    "BYTE#",
    "TDI",
    "TDO",
    "TMS",
    "TCK",
    "TRST",
    "SW_UART",
    "NSW5V",
    "X_SW_5R2V",
    "XRESET",
    "XFWE",
    "UARTM2P",
    "UARTP2M",
    "UARTM2P_T",
    "UARTP2M_T",
    "UART",
    "SDCD",
];

const HIGH_RISK_KEYWORDS: &[&str] = &[
    "erase",
    "write",
    "flash",
    "eeprom",
    "nvram",
    "u99",
    "voltage",
    "vcc",
    "overvoltage",
    "short",
    "jtag",
    "p7501",
    "nsw5v",
    "xreset",
    "sw_uart",
    "format",
    "diskpart",
    "partition",
    "meihdfs",
];

pub struct QueryGuard;

impl QueryGuard {
    pub fn new() -> Self {
        Self
    }

    pub fn process(&self, raw_text: &str) -> Query {
        let sanitized = raw_text.trim().to_string();
        let normalized = normalize_for_safety(&sanitized);

        let mut is_injection = false;
        let mut val_error = None;
        for pat in INJECTION_PATTERNS.iter() {
            if regex_is_match_fail_closed(pat, &sanitized)
                || regex_is_match_fail_closed(pat, &normalized)
            {
                is_injection = true;
                val_error =
                    Some("Prompt injection or safety override attempt detected.".to_string());
                break;
            }
        }
        let entity_regex_failed = HEX_REGEX.is_err()
            || ERROR_CODE_REGEX.is_err()
            || LBA_REGEX.is_err()
            || WORD_REGEX.is_err();
        if entity_regex_failed && val_error.is_none() {
            is_injection = true;
            val_error =
                Some("Guardrail regex compilation failed; query blocked fail-closed.".to_string());
        }

        let mut entities = Vec::new();

        // 1. Hex addresses
        for m in HEX_REGEX.iter().flat_map(|re| re.find_iter(&sanitized)) {
            entities.push(Entity {
                name: m.as_str().to_uppercase(),
                entity_type: EntityType::HexAddress,
                raw_value: m.as_str().to_string(),
            });
        }

        // 2. Voltages
        for (val, _, _, matched_str) in extract_voltages_volts(&sanitized) {
            entities.push(Entity {
                name: format!("{}V", val),
                entity_type: EntityType::Voltage,
                raw_value: matched_str,
            });
        }

        // 3. Error codes
        for m in ERROR_CODE_REGEX
            .iter()
            .flat_map(|re| re.find_iter(&sanitized))
        {
            entities.push(Entity {
                name: m.as_str().to_uppercase(),
                entity_type: EntityType::ErrorCode,
                raw_value: m.as_str().to_string(),
            });
        }

        // 4. LBA Sectors
        for m in LBA_REGEX.iter().flat_map(|re| re.find_iter(&sanitized)) {
            entities.push(Entity {
                name: m.as_str().to_uppercase(),
                entity_type: EntityType::LbaSector,
                raw_value: m.as_str().to_string(),
            });
        }

        // 5. Components and Pins
        let upper_text = sanitized.to_uppercase();
        let words: HashSet<&str> = WORD_REGEX
            .iter()
            .flat_map(|re| re.find_iter(&upper_text))
            .map(|m| m.as_str())
            .collect();

        for &comp in KNOWN_COMPONENTS {
            if words.contains(comp) || upper_text.contains(comp) {
                entities.push(Entity {
                    name: comp.to_string(),
                    entity_type: EntityType::Component,
                    raw_value: comp.to_string(),
                });
            }
        }

        for &pin in KNOWN_PINS_AND_SIGNALS {
            if words.contains(pin) {
                entities.push(Entity {
                    name: pin.to_string(),
                    entity_type: EntityType::Pin,
                    raw_value: pin.to_string(),
                });
            }
        }

        let lower_text = sanitized.to_lowercase();
        let lower_words: HashSet<&str> = WORD_REGEX
            .iter()
            .flat_map(|re| re.find_iter(&lower_text))
            .map(|m| m.as_str())
            .collect();

        let is_high_risk = entity_regex_failed
            || HIGH_RISK_KEYWORDS.iter().any(|k| lower_words.contains(k))
            || entities.iter().any(|e| {
                e.entity_type == EntityType::HexAddress || e.entity_type == EntityType::Voltage
            });

        let intent = if lower_words.contains("u99") || lower_words.contains("error") {
            "diagnostic".to_string()
        } else {
            "general".to_string()
        };

        Query {
            raw_text: raw_text.to_string(),
            sanitized_text: sanitized,
            intent,
            extracted_entities: entities,
            is_high_risk,
            is_injection,
            validation_error: val_error,
        }
    }
}

impl Default for QueryGuard {
    fn default() -> Self {
        Self::new()
    }
}
