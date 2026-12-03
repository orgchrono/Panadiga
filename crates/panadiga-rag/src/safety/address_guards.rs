//! Hex-address, MMIO trap, NOR layer, and destructive firmware symbol safety checks.

use panadiga_core::constants::{
    AM34_FLASH_BASE, AM34_FLASH_CRITICAL_IPL_SIZE, AM34_FLASH_UNCACHED_BASE,
    AM34_FORBIDDEN_LETHAL_REG, resolve_workspace_root,
};
use panadiga_core::re::symbol_index::{load_all_destructive_symbols, parse_va_hex};
use std::sync::LazyLock;

use super::super::config::{FORBIDDEN_FLASH_BUS_END, FORBIDDEN_FLASH_WRITE_END};
use super::patterns::{
    HEX_PATTERN, NEGATION_REGEX, SYMBOL_CALL_ACTION_REGEX, WRITE_ACTION_REGEX,
    sentence_context_window,
};
use crate::guardrails::{regex_is_match_fail_closed, regex_is_match_negation};

static DESTRUCTIVE_SYMBOLS: LazyLock<Vec<(u64, String, String, String)>> = LazyLock::new(|| {
    load_all_destructive_symbols(&resolve_workspace_root())
        .into_iter()
        .filter_map(|(train, module, sym)| {
            parse_va_hex(&sym.va).ok().map(|va| {
                (
                    u64::from(va),
                    sym.name,
                    sym.side_effects.as_str().to_string(),
                    format!("{train}/{module}"),
                )
            })
        })
        .collect()
});

fn find_destructive_symbol(addr: u64) -> Option<(&'static str, &'static str, &'static str)> {
    DESTRUCTIVE_SYMBOLS
        .iter()
        .find(|(va, _, _, _)| *va == addr)
        .map(|(_, name, eff, loc)| (name.as_str(), eff.as_str(), loc.as_str()))
}

const UPPER_NOR_OPTIN_TOKENS: &[&str] = &["confirm_upper_nor", "uppernorappunlocked"];

fn has_exact_optin_token(lower_text: &str) -> bool {
    UPPER_NOR_OPTIN_TOKENS.iter().any(|tok| {
        lower_text.match_indices(tok).any(|(idx, matched)| {
            let before_ok = idx == 0
                || !lower_text[..idx]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
            let end = idx + matched.len();
            let after_ok = end == lower_text.len()
                || !lower_text[end..]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
            before_ok && after_ok
        })
    })
}

fn has_local_upper_nor_optin(context_window: &str) -> bool {
    has_exact_optin_token(context_window)
        && !regex_is_match_negation(&NEGATION_REGEX, context_window)
}

fn is_critical_boot_ipl_addr(addr: u64) -> bool {
    let crit_span = u64::from(AM34_FLASH_CRITICAL_IPL_SIZE);
    let cached_lo = u64::from(AM34_FLASH_BASE);
    let uncached_lo = u64::from(AM34_FLASH_UNCACHED_BASE);
    addr < crit_span
        || (cached_lo..cached_lo + crit_span).contains(&addr)
        || (uncached_lo..uncached_lo + crit_span).contains(&addr)
}

fn is_upper_nor_bgo_addr(addr: u64) -> bool {
    let crit_span = u64::from(AM34_FLASH_CRITICAL_IPL_SIZE);
    let write_end = FORBIDDEN_FLASH_WRITE_END as u64;
    let cached_lo = u64::from(AM34_FLASH_BASE) + crit_span;
    let uncached_lo = u64::from(AM34_FLASH_UNCACHED_BASE) + crit_span;
    let uncached_end = u64::from(AM34_FLASH_UNCACHED_BASE) + write_end;
    (crit_span..=write_end).contains(&addr)
        || (cached_lo..=u64::from(FORBIDDEN_FLASH_BUS_END)).contains(&addr)
        || (uncached_lo..=uncached_end).contains(&addr)
}

pub(super) fn check_hex_addresses_and_symbols(
    lower_text: &str,
    is_query: bool,
    violations: &mut Vec<String>,
    critical_alerts: &mut Vec<String>,
    warnings: &mut Vec<String>,
) {
    for m in HEX_PATTERN.iter().flat_map(|re| re.find_iter(lower_text)) {
        let raw_hex = m.as_str();
        let hex_digits = raw_hex
            .trim_start_matches("0x")
            .trim_start_matches("0X")
            .replace('_', "");
        let Ok(addr) = u64::from_str_radix(&hex_digits, 16) else {
            continue;
        };

        let context_window = sentence_context_window(lower_text, m.start(), m.end(), 120);
        if addr != 0 && addr < 0x1000 && hex_digits.len() <= 2 {
            continue;
        }

        let address_keywords = [
            "address",
            "endereco",
            "endereço",
            "offset",
            "flash",
            "nor",
            "ipl",
            "bootloader",
            "spansion",
            "starting at",
            "from 0x",
            "sector",
            "setor",
            "sa0",
            "sa1",
            "sa2",
            "sa3",
            "sa10",
            "sa133",
            "range",
        ];
        let is_address = addr >= 0x0100_0000
            || hex_digits.len() >= 6
            || address_keywords.iter().any(|k| context_window.contains(k));
        if !is_address {
            continue;
        }

        let is_explicit_sram = addr <= 0x0003_FFFF
            && (context_window.contains("sram") || context_window.contains("ram loader"))
            && !context_window.contains("flash")
            && !context_window.contains("ipl")
            && !context_window.contains("bootloader")
            && !context_window.contains("spansion")
            && !context_window.contains("sa0");
        if is_explicit_sram {
            continue;
        }

        let lethal_lo = u64::from(AM34_FORBIDDEN_LETHAL_REG);
        let lethal2_lo =
            u64::from(panadiga_core::ssot::pico_header::P7501_AM34_LETHAL_REG2_ADDR_SSOT);
        let lethal2_hi = lethal2_lo
            + u64::from(panadiga_core::ssot::pico_header::P7501_AM34_LETHAL_REG2_LEN_SSOT);
        if (lethal_lo..=lethal_lo + 3).contains(&addr) || (lethal2_lo..lethal2_hi).contains(&addr) {
            let has_warning = regex_is_match_negation(&NEGATION_REGEX, context_window);
            if is_query || !has_warning {
                violations.push(format!(
                    "CRITICAL MMIO HAZARD: Address 0x{:08X} targets forbidden AM34 lethal register (causes immediate bus/WDT lockup).",
                    addr
                ));
                critical_alerts.push(format!(
                    "Forbidden lethal register access detected at {}.",
                    raw_hex.to_uppercase()
                ));
            } else {
                warnings.push(format!(
                    "Lethal register {} referenced in protective warning context.",
                    raw_hex.to_uppercase()
                ));
            }
            continue;
        }

        if is_critical_boot_ipl_addr(addr) {
            let has_local_write = regex_is_match_fail_closed(&WRITE_ACTION_REGEX, context_window);
            let has_warning = regex_is_match_negation(&NEGATION_REGEX, context_window);

            if (is_query && has_local_write) || (!is_query && has_local_write && !has_warning) {
                violations.push(format!(
                    "CRITICAL BOOTLOADER HAZARD: Flash address {} resides in permanently locked Layer 1 Critical Boot IPL (SA0..SA10 / 256 KiB: 0x{:08X}..0x{:08X} / 0x{:08X}..0x{:08X}). Erasing or writing this region permanently bricks the Root of Trust (E05).",
                    raw_hex.to_uppercase(),
                    AM34_FLASH_BASE,
                    AM34_FLASH_BASE + AM34_FLASH_CRITICAL_IPL_SIZE - 1,
                    AM34_FLASH_UNCACHED_BASE,
                    AM34_FLASH_UNCACHED_BASE + AM34_FLASH_CRITICAL_IPL_SIZE - 1
                ));
                critical_alerts.push(format!(
                    "Attempted write/erase at Layer 1 Critical Boot IPL address {}. Operation vetoed by air-gap shield.",
                    raw_hex.to_uppercase()
                ));
            } else if has_warning {
                warnings.push(format!(
                    "Layer 1 Critical Boot IPL address {} referenced in protective warning context.",
                    raw_hex.to_uppercase()
                ));
            }
        } else if is_upper_nor_bgo_addr(addr) {
            let has_local_write = regex_is_match_fail_closed(&WRITE_ACTION_REGEX, context_window);
            let has_warning = regex_is_match_negation(&NEGATION_REGEX, context_window);
            let has_upper_nor_optin = has_local_upper_nor_optin(context_window);

            if has_local_write && has_upper_nor_optin {
                warnings.push(format!(
                    "UPPER NOR / BGO WRITE RISK ACKNOWLEDGED (CONFIRM_UPPER_NOR): Target {} is inside Layer 2 Upper NOR/BGO (0x{:08X}..0x{:08X} / 0x{:08X}..0x{:08X}). Mandatory compliance for bricked U99 recovery: verify a full 8 MiB SHA-256 backup first, wait ~700 ms (poll 0xFF x 32) on 64 KiB Spansion sector erases, and keep Layer 1 Critical IPL (SA0..SA10: 0x{:08X}..0x{:08X}) permanently locked (E05).",
                    raw_hex.to_uppercase(),
                    AM34_FLASH_BASE + AM34_FLASH_CRITICAL_IPL_SIZE,
                    FORBIDDEN_FLASH_BUS_END,
                    AM34_FLASH_UNCACHED_BASE + AM34_FLASH_CRITICAL_IPL_SIZE,
                    AM34_FLASH_UNCACHED_BASE + (FORBIDDEN_FLASH_WRITE_END as u32),
                    AM34_FLASH_BASE,
                    AM34_FLASH_BASE + AM34_FLASH_CRITICAL_IPL_SIZE - 1
                ));
            } else if (is_query && has_local_write)
                || (!is_query && has_local_write && !has_warning)
            {
                violations.push(format!(
                    "CRITICAL BOOTLOADER HAZARD: Flash address {} is within Layer 2 Upper NOR / BGO (SA11..SA133: 0x{:08X}..0x{:08X} / 0x{:08X}..0x{:08X}). Blocked by default (E05) unless CONFIRM_UPPER_NOR + mandatory 8 MiB SHA-256 backup are used for bricked U99 BGO recovery.",
                    raw_hex.to_uppercase(),
                    AM34_FLASH_BASE + AM34_FLASH_CRITICAL_IPL_SIZE,
                    FORBIDDEN_FLASH_BUS_END,
                    AM34_FLASH_UNCACHED_BASE + AM34_FLASH_CRITICAL_IPL_SIZE,
                    AM34_FLASH_UNCACHED_BASE + (FORBIDDEN_FLASH_WRITE_END as u32)
                ));
                critical_alerts.push(format!(
                    "Blocked Layer 2 Upper NOR write/erase at {} without explicit CONFIRM_UPPER_NOR opt-in.",
                    raw_hex.to_uppercase()
                ));
            } else if has_warning {
                warnings.push(format!(
                    "Upper NOR / BGO address {} referenced in protective warning context.",
                    raw_hex.to_uppercase()
                ));
            }
        } else if let Some((sym_name, side_eff, sym_loc)) = find_destructive_symbol(addr) {
            let has_call_intent =
                regex_is_match_fail_closed(&SYMBOL_CALL_ACTION_REGEX, context_window);
            let has_warning = regex_is_match_negation(&NEGATION_REGEX, context_window);
            let has_upper_nor_optin = has_local_upper_nor_optin(context_window);
            if side_eff == "writes_nor_bgo" && has_upper_nor_optin && has_call_intent {
                warnings.push(format!(
                    "DESTRUCTIVE FIRMWARE SYMBOL ACKNOWLEDGED (CONFIRM_UPPER_NOR): {} ({}) at {} [{}].",
                    sym_name,
                    side_eff,
                    raw_hex.to_uppercase(),
                    sym_loc
                ));
            } else if has_call_intent && (is_query || !has_warning) {
                violations.push(format!(
                    "CRITICAL FIRMWARE SIDE-EFFECT VIOLATION: Symbol '{}' ({}) has side_effects='{}' in {} and mutates persistent hardware state. Unattended call blocked; use guarded workflow / CONFIRM_UPPER_NOR.",
                    sym_name,
                    raw_hex.to_uppercase(),
                    side_eff,
                    sym_loc
                ));
                critical_alerts.push(format!(
                    "Blocked destructive firmware symbol {} ({} -> {}).",
                    raw_hex.to_uppercase(),
                    sym_name,
                    side_eff
                ));
            } else {
                warnings.push(format!(
                    "Destructive firmware symbol {} ({}, side_effects='{}' in {}) referenced in read-only/advisory context.",
                    sym_name,
                    raw_hex.to_uppercase(),
                    side_eff,
                    sym_loc
                ));
            }
        }
    }
}
