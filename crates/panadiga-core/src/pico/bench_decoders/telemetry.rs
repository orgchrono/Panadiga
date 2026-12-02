//! Command allowlist guard for safe read-only and interactive P7501 bench commands.

use anyhow::{Result, bail};

use super::command_policy::{
    contains_lethal_am34_address, is_ipl_sa0_sa10_token, payload_has_write_intent,
};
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

fn strip_tunnel_body<'a>(head: &str, full_cmd: &'a str) -> &'a str {
    let trimmed = full_cmd.trim();
    let after_head =
        if trimmed.len() >= head.len() && trimmed[..head.len()].eq_ignore_ascii_case(head) {
            trimmed[head.len()..].trim_start()
        } else {
            ""
        };
    if after_head.len() >= 4 && after_head[..4].eq_ignore_ascii_case("LOW:") {
        after_head[4..].trim_start()
    } else {
        after_head
    }
}

fn reject_uart_payload_writes(
    head: &str,
    raw_full: &str,
    decoded_payload: Option<&str>,
    allow_nvram_or_upper_writes: bool,
) -> Result<()> {
    if !matches!(
        head,
        "UARTSEND" | "UARTTXHEX" | "WAITTX" | "PANARSP" | "DIAGWATCH"
    ) {
        return Ok(());
    }
    let inner_body = strip_tunnel_body(head, raw_full);
    for candidate in [Some(inner_body), decoded_payload].into_iter().flatten() {
        let candidate_upper = candidate.to_ascii_uppercase();
        if !allow_nvram_or_upper_writes {
            for &tok in FORBIDDEN_BENCH_TOKENS {
                if candidate_upper.contains(tok) {
                    bail!("Forbidden bench token '{tok}' in {head} payload");
                }
            }
            if contains_lethal_am34_address(&candidate_upper) {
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
    let decoded_payload = extract_decoded_payload_text(head, normalized)?;
    reject_uart_payload_writes(head, normalized, decoded_payload.as_deref(), false)?;
    Ok(normalized.to_string())
}

fn decode_hex_ascii_raw(hex_tok: &str) -> Result<String> {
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
        .map(|b| if b.is_ascii() { b as char } else { ' ' })
        .collect())
}

fn extract_waittx_payload_token(raw_normalized: &str) -> Option<&str> {
    if let Some(after_first_quote) = raw_normalized.split('"').nth(2) {
        return after_first_quote.split_whitespace().next();
    }
    raw_normalized.split_whitespace().nth(4)
}

fn extract_decoded_payload_text(head: &str, raw_normalized: &str) -> Result<Option<String>> {
    match head {
        "UARTTXHEX" => {
            let Some(raw_tok) = raw_normalized.split_whitespace().nth(1) else {
                return Ok(None);
            };
            let payload_tok = if raw_tok
                .as_bytes()
                .get(..4)
                .is_some_and(|p| p.eq_ignore_ascii_case(b"LOW:"))
            {
                &raw_tok[4..]
            } else {
                raw_tok
            };
            if payload_tok.eq_ignore_ascii_case("BRK") || payload_tok.eq_ignore_ascii_case("BREAK")
            {
                return Ok(None);
            }
            Ok(Some(decode_hex_ascii_raw(payload_tok)?))
        }
        "WAITTX" => {
            // Format: WAITTX <timeout_ms> <NORMAL|JIG[:ms]|NOPULL> <"trigger"|trigger> <hex|BRK> [post_ms]
            let Some(payload_tok) = extract_waittx_payload_token(raw_normalized) else {
                return Ok(None);
            };
            if payload_tok.eq_ignore_ascii_case("BRK") || payload_tok.eq_ignore_ascii_case("BREAK")
            {
                return Ok(None);
            }
            Ok(Some(decode_hex_ascii_raw(payload_tok)?))
        }
        "PANARSP" => {
            let inner = strip_tunnel_body(head, raw_normalized);
            let mut decoded_chunks: Vec<String> = Vec::new();
            for tok in inner.split_whitespace() {
                if tok
                    .as_bytes()
                    .get(..4)
                    .is_some_and(|p| p.eq_ignore_ascii_case(b"HEX:"))
                {
                    decoded_chunks.push(decode_hex_ascii_raw(&tok[4..])?);
                }
            }
            if decoded_chunks.is_empty() {
                Ok(None)
            } else {
                Ok(Some(decoded_chunks.join(" ")))
            }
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

    let decoded_payload = extract_decoded_payload_text(head, normalized)?;
    let decoded_upper = decoded_payload.as_deref().map(str::to_ascii_uppercase);
    if contains_lethal_am34_address(&upper)
        || decoded_upper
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

    reject_uart_payload_writes(head, normalized, decoded_payload.as_deref(), true)?;
    if matches!(
        head,
        "UARTSEND" | "UARTTXHEX" | "WAITTX" | "PANARSP" | "DIAGWATCH"
    ) {
        let rest = normalized
            .get(head.len()..)
            .unwrap_or_default()
            .trim_start();
        Ok(if rest.is_empty() {
            head.to_string()
        } else {
            format!("{head} {rest}")
        })
    } else {
        Ok(upper)
    }
}

/// Returns `true` when an already-normalized Pico CLI command requires an ephemeral
/// `Plano B` authorization nonce before host dispatch.
#[must_use]
pub fn interactive_pico_command_requires_nonce(validated_cmd: &str) -> bool {
    let trimmed = validated_cmd.trim();
    let upper = trimmed.to_ascii_uppercase();
    let tokens: Vec<&str> = upper.split_whitespace().collect();
    let head = tokens.first().copied().unwrap_or_default();
    let arg1 = tokens.get(1).copied();

    if matches!(
        head,
        "FAST_WRITE"
            | "FAST_ERASE"
            | "ERASE"
            | "WRITEMEM"
            | "JOB"
            | "SURG"
            | "BLE_NOR_AUTH"
            | "BOOTSEL"
            | "PROBE_CFG"
            | "GDB"
            | "BRIDGE"
            | "BREAK_IN"
            | "BOOT_PROFILE"
            | "RESET"
            | "ENGAGE"
    ) {
        return true;
    }
    match head {
        "VAULT" => !matches!(arg1, None | Some("STATUS" | "LIST" | "VERIFY" | "DUMP")),
        "EEPROM" => !matches!(arg1, Some("INFO" | "READ")),
        "PAYLOAD" => !matches!(arg1, None | Some("LIST" | "INFO" | "SHOW")),
        "RECIPE" => !matches!(arg1, None | Some("STATUS" | "LIST" | "INFO")),
        "SECTOR" => arg1 == Some("PATCH"),
        "BLACKBOX" => tokens
            .iter()
            .skip(1)
            .any(|&t| matches!(t, "CLEAR" | "SNAP")),
        "JIGPIN" => tokens.iter().skip(1).any(|&t| t == "LOW"),
        "UARTSEND" | "UARTTXHEX" | "WAITTX" | "PANARSP" | "DIAGWATCH" => {
            let inner_body = strip_tunnel_body(head, trimmed);
            payload_has_write_intent(inner_body)
                || match extract_decoded_payload_text(head, trimmed) {
                    Ok(Some(decoded)) => payload_has_write_intent(&decoded),
                    Ok(None) => false,
                    Err(_) => true,
                }
        }
        _ => false,
    }
}
