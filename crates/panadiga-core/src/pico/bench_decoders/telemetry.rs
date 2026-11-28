//! Command allowlist guard for safe read-only and interactive P7501 bench commands.

use anyhow::{Result, bail};

use super::types::{FORBIDDEN_BENCH_TOKENS, SAFE_BENCH_COMMANDS};

fn normalize_single_line_command(command: &str) -> Result<&str> {
    let normalized = command.trim();
    if normalized.is_empty() {
        bail!("Empty bench command is not permitted");
    }
    if normalized.len() > crate::ssot::pico_header::P7501_CLI_LINE_MAX_SSOT as usize {
        bail!(
            "Command length {} exceeds P7501 CLI limit ({})",
            normalized.len(),
            crate::ssot::pico_header::P7501_CLI_LINE_MAX_SSOT
        );
    }
    if normalized.bytes().any(|b| !(0x20..=0x7E).contains(&b)) {
        bail!("Only single-line printable ASCII commands are permitted on P7501 serial CDC");
    }
    Ok(normalized)
}

fn reject_uart_payload_writes(
    head: &str,
    upper_full: &str,
    decoded_payload: Option<&str>,
    allow_nvram_or_upper_writes: bool,
) -> Result<()> {
    if !matches!(head, "UARTSEND" | "UARTTXHEX" | "WAITTX" | "PANARSP") {
        return Ok(());
    }
    let body = upper_full
        .split_once(head)
        .map(|(_, r)| r.trim())
        .unwrap_or("");
    let inner_body = body.strip_prefix("LOW:").map(str::trim).unwrap_or(body);
    for candidate in [Some(inner_body), decoded_payload].into_iter().flatten() {
        if !allow_nvram_or_upper_writes {
            for &tok in FORBIDDEN_BENCH_TOKENS {
                if candidate.contains(tok) {
                    bail!("Forbidden bench token '{tok}' in {head} payload");
                }
            }
            if contains_lethal_am34_address(candidate) {
                bail!("Lethal AM34 MMIO address inside {head} payload is blocked");
            }
            if payload_has_write_intent(candidate) {
                bail!("Write-intent payload inside {head} is blocked in safe bench mode");
            }
        } else if payload_has_write_intent(candidate)
            && candidate
                .split(|c: char| c.is_whitespace() || c == ':' || c == ',')
                .any(is_ipl_sa0_sa10_token)
        {
            bail!("IPL SA0..SA10 write/erase payload inside {head} is permanently Read-Only (E05)");
        }
    }
    Ok(())
}

/// Validates that `command` belongs strictly to the read-only P7501 bench allowlist.
pub fn validate_safe_bench_command(command: &str) -> Result<String> {
    let normalized = normalize_single_line_command(command)?;
    let upper_full = normalized.to_ascii_uppercase();
    let head = upper_full.split_whitespace().next().unwrap_or_default();
    if !SAFE_BENCH_COMMANDS.contains(&head) {
        bail!("Command '{head}' is outside SAFE_BENCH_COMMANDS");
    }
    for &tok in FORBIDDEN_BENCH_TOKENS {
        if upper_full.contains(tok) {
            bail!("Forbidden bench token '{tok}' in bench command");
        }
    }
    if contains_lethal_am34_address(&upper_full) {
        bail!("Lethal AM34 MMIO address 0xC000100C..0xC000100F / 0xDC0F0000 is blocked");
    }
    let decoded_payload = extract_decoded_payload_text(head, &upper_full)?;
    reject_uart_payload_writes(head, &upper_full, decoded_payload.as_deref(), false)?;
    Ok(normalized.to_string())
}

fn extract_hex_addr_tokens(raw_text: &str) -> Vec<u32> {
    raw_text
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter_map(|tok| {
            let no_us: String = tok.chars().filter(|&c| c != '_').collect();
            let upper = no_us.to_ascii_uppercase();
            let stripped = upper.strip_prefix("0X").unwrap_or(upper.as_str());
            let has_prefix = upper.starts_with("0X");
            if (has_prefix && !stripped.is_empty() || stripped.len() == 8)
                && stripped.len() <= 8
                && stripped.bytes().all(|b| b.is_ascii_hexdigit())
            {
                u32::from_str_radix(stripped, 16).ok()
            } else {
                None
            }
        })
        .collect()
}

fn parse_span_token_max_bytes(tok: &str) -> Option<u32> {
    let trimmed = tok.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    let clean = trimmed.strip_prefix("0X").unwrap_or(trimmed);
    if clean.is_empty() || clean.len() > 4 {
        return None;
    }
    let dec = clean.parse::<u32>().ok().unwrap_or(0);
    let hex = u32::from_str_radix(clean, 16).ok().unwrap_or(0);
    let best = dec.max(hex).min(4096);
    (best > 0).then_some(best)
}

fn contains_lethal_am34_address(upper_text: &str) -> bool {
    let compact: String = upper_text.chars().filter(|c| *c != '_').collect();
    if compact.contains("C000100C") || compact.contains("DC0F0000") {
        return true;
    }
    let tokens: Vec<&str> = upper_text
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|t| !t.is_empty())
        .collect();
    for (idx, &tok) in tokens.iter().enumerate() {
        let span = tokens
            .get(idx + 1)
            .and_then(|next| parse_span_token_max_bytes(next))
            .unwrap_or(4)
            .max(4) as usize;
        if extract_hex_addr_tokens(tok)
            .into_iter()
            .any(|addr| crate::pico::rsp_codec::policy::is_am34_lethal_mmio_address(addr, span))
        {
            return true;
        }
    }
    false
}

const IPL_SA0_SA10_PREFIXES: &[&str] = &[
    "8000", "8001", "8002", "8003", "8400", "8401", "8402", "8403",
];

fn is_ipl_sa0_sa10_token(token: &str) -> bool {
    let no_us: String = token
        .trim_end_matches([',', ';'])
        .chars()
        .filter(|&c| c != '_')
        .collect();
    let stripped = no_us.trim_start_matches("0X").trim_start_matches('$');
    if stripped.len() < 4 || !stripped.bytes().all(|b| b.is_ascii_hexdigit()) {
        return false;
    }
    if let Ok(addr) = u32::from_str_radix(stripped, 16)
        && crate::pico::rsp_codec::policy::is_critical_ipl_boot_address(addr, 4)
    {
        return true;
    }
    IPL_SA0_SA10_PREFIXES
        .iter()
        .any(|prefix| stripped.starts_with(prefix))
}

fn payload_has_write_intent(upper_text: &str) -> bool {
    let trimmed = upper_text.trim();
    if trimmed.starts_with('$') {
        let body = trimmed.trim_start_matches('$');
        if body.starts_with('M')
            || body.starts_with('X')
            || body.starts_with("VFLASHERASE")
            || body.starts_with("VFLASHWRITE")
        {
            return true;
        }
    }
    let words: Vec<&str> = trimmed
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$'))
        .filter(|w| !w.is_empty())
        .collect();
    words.iter().enumerate().any(|(idx, &w)| {
        matches!(
            w,
            "WRITE"
                | "ERASE"
                | "PATCH"
                | "FAST_WRITE"
                | "FAST_ERASE"
                | "WRITEMEM"
                | "MEMW"
                | "MW"
                | "MB"
                | "MH"
                | "WB"
                | "WH"
                | "WW"
                | "PW"
                | "PB"
                | "PH"
                | "PO"
                | "EB"
                | "EW"
                | "SW"
                | "POKE"
                | "WMEM"
                | "JEDEC"
                | "VFLASH"
        ) || (matches!(w, "W" | "E") && idx + 1 < words.len())
            || (w.starts_with("$M") || w.starts_with("$X"))
    })
}

fn decode_hex_ascii_upper(hex_tok: &str) -> Result<String> {
    let clean = hex_tok.trim();
    if clean.is_empty()
        || !clean.len().is_multiple_of(2)
        || !clean.bytes().all(|b| b.is_ascii_hexdigit())
    {
        bail!("Invalid hex payload token '{clean}'");
    }
    let decoded = hex::decode(clean)?;
    Ok(decoded
        .into_iter()
        .map(|b| {
            if b.is_ascii() {
                (b as char).to_ascii_uppercase()
            } else {
                ' '
            }
        })
        .collect())
}

fn extract_decoded_payload_text(head: &str, normalized_upper: &str) -> Result<Option<String>> {
    match head {
        "UARTTXHEX" => {
            let Some(raw_tok) = normalized_upper.split_whitespace().nth(1) else {
                return Ok(None);
            };
            let payload_tok = raw_tok.strip_prefix("LOW:").unwrap_or(raw_tok);
            if matches!(payload_tok, "BRK" | "BREAK") {
                return Ok(None);
            }
            Ok(Some(decode_hex_ascii_upper(payload_tok)?))
        }
        "WAITTX" => {
            // Format: WAITTX <timeout_ms> <NORMAL|JIG[:ms]|NOPULL> "<trigger>" <hex|BRK> [post_ms]
            let Some(after_first_quote) = normalized_upper.split('"').nth(2) else {
                return Ok(None);
            };
            let Some(payload_tok) = after_first_quote.split_whitespace().next() else {
                return Ok(None);
            };
            if matches!(payload_tok, "BRK" | "BREAK") {
                return Ok(None);
            }
            Ok(Some(decode_hex_ascii_upper(payload_tok)?))
        }
        _ => Ok(None),
    }
}

/// Validates an interactive Pico CDC serial command against the SSOT catalog and hardware barriers.
pub fn validate_interactive_pico_command(command: &str) -> Result<String> {
    let normalized = normalize_single_line_command(command)?;
    let upper = normalized.to_ascii_uppercase();
    let head = upper.split_whitespace().next().unwrap_or_default();
    if !crate::ssot::spec::check_known_pico_command_id(head) {
        bail!("Command '{head}' is outside SSOT Pico CLI catalog");
    }

    let decoded_payload = extract_decoded_payload_text(head, &upper)?;
    if contains_lethal_am34_address(&upper)
        || decoded_payload
            .as_deref()
            .is_some_and(contains_lethal_am34_address)
    {
        bail!(
            "Lethal AM34 MMIO address 0xC000100C..0xC000100F / 0xDC0F0000 is permanently blocked"
        );
    }

    let is_sector_patch = head == "SECTOR" && upper.split_whitespace().nth(1) == Some("PATCH");
    if matches!(head, "FAST_WRITE" | "FAST_ERASE" | "ERASE" | "WRITEMEM") || is_sector_patch {
        if (matches!(head, "FAST_WRITE" | "FAST_ERASE") || is_sector_patch)
            && !upper.split_whitespace().any(|t| t == "CONFIRM_UPPER_NOR")
        {
            bail!("{head} requires explicit CONFIRM_UPPER_NOR token");
        }
        if upper.split_whitespace().skip(1).any(is_ipl_sa0_sa10_token) {
            bail!("IPL SA0..SA10 write target is permanently Read-Only (E05)");
        }
    }

    reject_uart_payload_writes(head, &upper, decoded_payload.as_deref(), true)?;
    Ok(upper)
}
