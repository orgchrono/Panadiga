//! Hex-address, MMIO trap, IPL SA0..SA10, and GDB RSP write-intent policy helpers for P7501 commands.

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

const MAX_FAIL_CLOSED_SPAN_BYTES: u32 = 0x1000_0000;

fn parse_span_token_max_bytes(tok: &str) -> Option<u32> {
    let no_us: String = tok
        .trim_matches(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .chars()
        .filter(|&c| c != '_')
        .collect();
    let clean = no_us.strip_prefix("0X").unwrap_or(&no_us);
    if clean.is_empty() {
        return None;
    }
    if clean.len() > 8 {
        return clean
            .bytes()
            .all(|b| b.is_ascii_hexdigit())
            .then_some(MAX_FAIL_CLOSED_SPAN_BYTES);
    }
    let dec = clean.parse::<u64>().ok().unwrap_or(0);
    let hex = u64::from_str_radix(clean, 16).ok().unwrap_or(0);
    let best = dec.max(hex).min(u64::from(MAX_FAIL_CLOSED_SPAN_BYTES));
    u32::try_from(best).ok().filter(|&v| v > 0)
}

pub(super) fn contains_lethal_am34_address(upper_text: &str) -> bool {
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

fn normalize_policy_token(token: &str) -> String {
    let no_us: String = token
        .trim()
        .trim_end_matches([',', ';'])
        .chars()
        .filter(|&c| c != '_')
        .collect();
    no_us.to_ascii_uppercase()
}

fn is_sa0_sa10_sector_token(token: &str) -> bool {
    let upper = normalize_policy_token(token);
    if let Some(sa_num_str) = upper.strip_prefix("SA")
        && !sa_num_str.is_empty()
        && sa_num_str.bytes().all(|b| b.is_ascii_digit())
        && let Ok(sa_num) = sa_num_str.parse::<u32>()
    {
        return sa_num <= 10;
    }
    false
}

fn parse_addr_token_for_policy(token: &str) -> Option<u32> {
    let upper = normalize_policy_token(token);
    let (has_rsp_write_prefix, after_op) = if let Some(rest) = upper
        .strip_prefix("$M")
        .or_else(|| upper.strip_prefix("$X"))
        .or_else(|| upper.strip_prefix('M'))
        .or_else(|| upper.strip_prefix('X'))
    {
        if rest.starts_with("0X")
            || (rest.len() == 8 && rest.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            (true, rest)
        } else {
            (false, upper.as_str())
        }
    } else {
        (false, upper.as_str())
    };
    let has_0x = after_op.starts_with("0X");
    let has_dollar = after_op.starts_with('$');
    let stripped = after_op.trim_start_matches("0X").trim_start_matches('$');
    if stripped.is_empty() || stripped.len() > 8 || !stripped.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }
    if !(has_rsp_write_prefix || has_0x || has_dollar || stripped.len() == 8) {
        return None;
    }
    u32::from_str_radix(stripped, 16).ok()
}

pub(super) fn text_touches_ipl_or_cs0_alias(text: &str) -> bool {
    let tokens: Vec<&str> = text
        .split(|c: char| {
            c.is_whitespace()
                || matches!(
                    c,
                    ',' | ';' | ':' | '=' | '(' | ')' | '[' | ']' | '<' | '>' | '#' | '"'
                )
        })
        .filter(|t| !t.is_empty())
        .collect();
    for (idx, &tok) in tokens.iter().enumerate() {
        if is_sa0_sa10_sector_token(tok) {
            return true;
        }
        let Some(addr) = parse_addr_token_for_policy(tok) else {
            continue;
        };
        let span = tokens
            .get(idx + 1)
            .and_then(|next| parse_span_token_max_bytes(next))
            .unwrap_or(4) as usize;
        if crate::pico::rsp_codec::policy::is_critical_ipl_boot_address(addr, span)
            || crate::pico::rsp_codec::policy::is_cs0_alias_mirror_for_flash(
                addr,
                span,
                crate::constants::AM34_FLASH_SIZE as u64,
            )
        {
            return true;
        }
    }
    false
}

fn is_case_sensitive_rsp_write_word(raw_w: &str) -> bool {
    if raw_w.starts_with("$M") || raw_w.starts_with("$X") {
        return true;
    }
    if let Some(rest) = raw_w.strip_prefix('M').or_else(|| raw_w.strip_prefix('X')) {
        let hex = rest
            .strip_prefix("0x")
            .or_else(|| rest.strip_prefix("0X"))
            .unwrap_or(rest);
        return hex.len() >= 8 && hex.bytes().all(|b| b.is_ascii_hexdigit() || b == b'_');
    }
    false
}

pub(super) fn payload_has_write_intent(raw_text: &str) -> bool {
    let trimmed = raw_text.trim();
    if let Some(body) = trimmed.strip_prefix('$') {
        let body_upper = body.to_ascii_uppercase();
        // Case-sensitive GDB RSP memory write `$M`/`$X` vs read `$m`
        if body.starts_with('M')
            || body.starts_with('X')
            || body_upper.starts_with("VFLASHERASE")
            || body_upper.starts_with("VFLASHWRITE")
            || body_upper.starts_with("QRCMD")
        {
            return true;
        }
    }
    let words: Vec<&str> = trimmed
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$'))
        .filter(|w| !w.is_empty())
        .collect();
    words.iter().enumerate().any(|(idx, &raw_w)| {
        let w_up = raw_w.to_ascii_uppercase();
        let w_bare = w_up.strip_prefix('$').unwrap_or(&w_up);
        matches!(
            w_bare,
            "WRITE"
                | "WRITE32"
                | "ERASE"
                | "PATCH"
                | "FORMAT"
                | "JUMP"
                | "PANAMON_TXN"
                | "NORUNLOCK"
                | "QRCMD"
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
                | "JEDEC_ERASE"
                | "JEDEC_PROG"
                | "BGO_BITCLEAR"
                | "CALL"
                | "PASSTHROUGH"
                | "VFLASH"
                | "PROG"
                | "MEMSET"
                | "BURN"
        ) || (matches!(w_bare, "W" | "E" | "P") && idx + 1 < words.len())
            || is_case_sensitive_rsp_write_word(raw_w)
    })
}
