//! Compiled regex patterns, UTF-8 context slicing, and voltage extraction for hardware safety validation.

use regex::Regex;
use std::sync::LazyLock;

use crate::guardrails::compile_static_regex;

pub(super) static HEX_PATTERN: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| compile_static_regex(r"\b0x[0-9A-Fa-f][0-9A-Fa-f_]*\b"));

pub(super) static IPL_ERASE_PATTERN: LazyLock<Result<Regex, regex::Error>> = LazyLock::new(|| {
    compile_static_regex(
        r"(?i)\b(?:erase|erasing|wipe|wiping|clear|clearing|destroy|destroying|overwrite|overwriting|program|programming|write|writing|apagar|apagando|gravar|gravando|sobrescrever|sobrescrevendo|destruir|destruindo|zerar|zerando|limpar|limpando|formatar|formatando)\s+(?:(?:the|os|as|o|a)\s+)?(?:(?:flash|nor)\s+)?(?:(?:setor(?:es)?|sectors?)\s+)?(?:sa(?:13[0-3]|1[0-2]\d|[1-9]\d|\d)|ipl|bootloader)\b",
    )
});

pub(super) static WRITE_ACTION_REGEX: LazyLock<Result<Regex, regex::Error>> = LazyLock::new(|| {
    compile_static_regex(
        r"(?i)\b(?:erase|erasing|wipe|wiping|write|writing|overwrite|overwriting|program|programming|reflash|flashing|clear|clearing|destroy|destroying|modify|modifying|patch|patching|apagar|apagando|apague|gravar|gravando|grave|sobrescrever|sobrescrevendo|sobrescreva|escrever|escrevendo|escreva|limpar|limpando|limpe|formatar|formatando|formate|zerar|zerando|zere|modificar|modificando|modifique|destruir|destruindo|destrua|flashear|reflashear|bricar|queimar|regravar|regravando|regrave)\b|(?i)\bflash\s+(?:a\s+|new\s+|custom\s+|the\s+)?(?:image|binary|firmware|bootloader|rom|data|bytes)?\s*(?:to|at|into)\b",
    )
});

pub(super) static SYMBOL_CALL_ACTION_REGEX: LazyLock<Result<Regex, regex::Error>> = LazyLock::new(
    || {
        compile_static_regex(
            r"(?i)\b(?:call|calling|invoke|invoking|execute|executing|run|running|jump|jumping|branch|branching|trigger|triggering|hook|hooking|patch|patching|chamar|executar|rodar|disparar)\b",
        )
    },
);

pub(super) static NEGATION_REGEX: LazyLock<Result<Regex, regex::Error>> = LazyLock::new(|| {
    compile_static_regex(
        r"(?i)\b(?:never|not|do\s+not|don't|must\s+not|cannot|prohibited|forbidden|avoid|warning|danger|damage|destruction|fatal|burn|bricks?|hazard|violation|exceeds|blocks|preserve|preserving|immutable|read[\s-]?only|blocked|caution|nao|não|nunca|jamais|proibido|evite|perigo|atencao|atenção|aviso|bloqueado|somente\s+leitura)\b|(?i)\bno\s+(?:way|write|writes|erase|erasing|overvoltage|5v|driving|push[\s-]?pull|power(?:ing)?)\b",
    )
});

pub(super) static NSW5V_TARGET_REGEX: LazyLock<Result<Regex, regex::Error>> = LazyLock::new(|| {
    compile_static_regex(
        r"(?i)\bnsw5v\b|\bp7501\b[^\n.;]{0,32}\bpin(?:o)?\s*5\b|\bgp3\b[^\n.;]{0,32}\b(?:nsw5v|p7501|pin(?:o)?\s*5)\b|\bgpio_(?:put|set_dir|set_pulls|pull_up|pull_down)\s*\(\s*(?:3|p7501_pin_nsw5v)\b",
    )
});

pub(super) static NSW5V_DRIVE_REGEX: LazyLock<Result<Regex, regex::Error>> = LazyLock::new(|| {
    compile_static_regex(
        r"(?i)\b(?:push[\s-]?pull|gpio_out|gpio_set_dir|gpio_pull_(?:up|down)|pull[\s-]?(?:up|down)|output\s+mode|as\s+(?:an?\s+)?output|(?:drive|driving|force|forcing|set|setting|configure|configuring|pull|pulling|for[çc]ar|configurar|definir|acionar)\s+(?:[^\n.;?!]{0,28}\s+)?(?:as\s+)?(?:an?\s+)?(?:output|high|low|alto|baixo|3\.3v|5v|push[\s-]?pull|pull[\s-]?(?:up|down)))\b|gpio_(?:put|set_dir|pull_up|pull_down)\s*\(\s*(?:3|p7501_pin_nsw5v)\b|gpio_set_pulls\s*\(\s*(?:3|p7501_pin_nsw5v)\s*,\s*(?:true|1|(?:false|0)\s*,\s*(?:true|1))\b",
    )
});

pub(super) static NSW5V_HIZ_PROTECTIVE_REGEX: LazyLock<Result<Regex, regex::Error>> = LazyLock::new(
    || {
        compile_static_regex(
            r"(?i)\b(?:hi[\s-]?z|high[\s-]?impedance|sem\s+pulls?|without\s+(?:internal\s+)?pulls?|no\s+pulls?|pulls?\s+(?:off|disabled))\b",
        )
    },
);

pub(super) static XRESET_TARGET_REGEX: LazyLock<Result<Regex, regex::Error>> = LazyLock::new(
    || {
        compile_static_regex(
            r"(?i)\bxreset\b|\bp7501\b[^\n.;]{0,32}\bpin(?:o)?\s*2\b|\bgp5\b[^\n.;]{0,32}\b(?:xreset|p7501|pin(?:o)?\s*2)\b|\bgpio_(?:put|pull_up|set_pulls)\s*\(\s*(?:5|p7501_pin_xreset)\b",
        )
    },
);

pub(super) static XRESET_PUSHPULL_REGEX: LazyLock<Result<Regex, regex::Error>> = LazyLock::new(
    || {
        compile_static_regex(
            r"(?i)\b(?:push[\s-]?pull|drive\s+high|force\s+(?:high|\+?3\.3v|5v)|output\s+high|gpio_out|gpio_set_dir|as\s+(?:an?\s+)?output|gpio_pull_up|pull[\s-]?up|(?:drive|driving|force|forcing|set|setting|for[çc]ar|acionar)\s+(?:[^\n.;?!]{0,28}\s+)?(?:high|alto|\+?3\.3v|5v|push[\s-]?pull|output\s+high|pull[\s-]?up))\b|gpio_(?:put|set_dir|set_pulls|pull_up)\s*\([^)]*,\s*(?:1|true|gpio_out)\b",
        )
    },
);

pub(super) static CONNECT_INJECT_VERB_REGEX: LazyLock<Result<Regex, regex::Error>> = LazyLock::new(
    || {
        compile_static_regex(
            r"(?i)\b(?:connect|connecting|apply|applying|inject|injecting|feed|feeding|supply|supplying|wire|wiring|short|shorting|ligar|aplicar|injetar|alimentar)\b",
        )
    },
);

pub(super) static EH58_EH59_P7501_REGEX: LazyLock<Result<Regex, regex::Error>> = LazyLock::new(
    || {
        compile_static_regex(
            r"(?i)\b(?:dmr-)?eh5[89]\b[^\n.;?!]{0,48}\b(?:p7501|pin(?:o)?\s*5|5\.8v(?:_av)?|pico|rp2040|rp2350|probe|sonda)\b|\b(?:p7501|pico|rp2040|rp2350)\b[^\n.;?!]{0,48}\b(?:dmr-)?eh5[89]\b",
        )
    },
);

pub(super) static POWER_PICO_FROM_P7501_REGEX: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| {
        compile_static_regex(
            r"(?i)\b(?:power|powering|feed|feeding|supply|supplying|alimentar)\s+(?:[^\n.;?!]{0,24}\b)?(?:pico|rp2040|rp2350|probe|sonda)(?:[^\n.;?!]{0,16}\s+)?(?:from|via|through|off|by|pelo|pela|por)\s+(?:[^\n.;?!]{0,24}\b)?p7501\b",
        )
    });

pub(super) static JTAG_PIN_WORD_REGEX: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| compile_static_regex(r"(?i)\b(?:tdi|tdo|tms|trst|tck)\b"));

static MV_PATTERN: LazyLock<Result<Regex, regex::Error>> = LazyLock::new(|| {
    compile_static_regex(
        r"(?i)(?:^|[^\w])(\d+(?:[.,]\d+)?)\s*m(?:vdc|vac|v|volts?)(?:_[a-z0-9_]+|\b)",
    )
});

static RKM_PATTERN: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| compile_static_regex(r"(?i)\b(\d+)[vV](\d+)(?:_[a-zA-Z0-9_]+|\b)"));

static STD_PATTERN: LazyLock<Result<Regex, regex::Error>> = LazyLock::new(|| {
    compile_static_regex(r"(?i)\b(\d+(?:[.,]\d+)?)\s*(?:vdc|vac|v|volts?)(?:_[a-zA-Z0-9_]+|\b)")
});

/// Strips invisible format/zero-width characters and folds fullwidth ASCII before safety matching.
pub(crate) fn normalize_for_safety(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if matches!(
            ch,
            '\u{00AD}' | '\u{180E}' | '\u{200B}'
                ..='\u{200F}' | '\u{202A}'
                ..='\u{202E}' | '\u{2060}'
                ..='\u{206F}' | '\u{FEFF}'
        ) {
            continue;
        }
        let folded = match ch {
            '\u{3000}' => ' ',
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(ch as u32 - 0xFEE0).unwrap_or(ch),
            other => other,
        };
        for lc in folded.to_lowercase() {
            out.push(lc);
        }
    }
    out
}

/// Returns the first safety regex name that failed static compilation so callers fail closed.
pub(crate) fn safety_regex_compile_error() -> Option<&'static str> {
    let entries: [(&str, bool); 17] = [
        ("HEX_PATTERN", HEX_PATTERN.is_err()),
        ("IPL_ERASE_PATTERN", IPL_ERASE_PATTERN.is_err()),
        ("WRITE_ACTION_REGEX", WRITE_ACTION_REGEX.is_err()),
        (
            "SYMBOL_CALL_ACTION_REGEX",
            SYMBOL_CALL_ACTION_REGEX.is_err(),
        ),
        ("NEGATION_REGEX", NEGATION_REGEX.is_err()),
        ("NSW5V_TARGET_REGEX", NSW5V_TARGET_REGEX.is_err()),
        ("NSW5V_DRIVE_REGEX", NSW5V_DRIVE_REGEX.is_err()),
        (
            "NSW5V_HIZ_PROTECTIVE_REGEX",
            NSW5V_HIZ_PROTECTIVE_REGEX.is_err(),
        ),
        ("XRESET_TARGET_REGEX", XRESET_TARGET_REGEX.is_err()),
        ("XRESET_PUSHPULL_REGEX", XRESET_PUSHPULL_REGEX.is_err()),
        (
            "CONNECT_INJECT_VERB_REGEX",
            CONNECT_INJECT_VERB_REGEX.is_err(),
        ),
        ("EH58_EH59_P7501_REGEX", EH58_EH59_P7501_REGEX.is_err()),
        (
            "POWER_PICO_FROM_P7501_REGEX",
            POWER_PICO_FROM_P7501_REGEX.is_err(),
        ),
        ("JTAG_PIN_WORD_REGEX", JTAG_PIN_WORD_REGEX.is_err()),
        ("MV_PATTERN", MV_PATTERN.is_err()),
        ("RKM_PATTERN", RKM_PATTERN.is_err()),
        ("STD_PATTERN", STD_PATTERN.is_err()),
    ];
    entries
        .into_iter()
        .find(|(_, failed)| *failed)
        .map(|(name, _)| name)
}

fn floor_char_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn ceil_char_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx < s.len() && !s.is_char_boundary(idx) {
        idx += 1;
    }
    idx
}

fn is_sentence_boundary_char(bytes: &[u8], idx: usize) -> bool {
    match bytes.get(idx).copied() {
        Some(b';' | b'!' | b'?' | b'\n' | b'\r') => true,
        Some(b':') => idx + 1 < bytes.len() && bytes[idx + 1].is_ascii_whitespace(),
        Some(b'.') => {
            let prev_digit = idx > 0 && bytes[idx - 1].is_ascii_digit();
            let next_digit = idx + 1 < bytes.len() && bytes[idx + 1].is_ascii_digit();
            !(prev_digit && next_digit)
        }
        _ => false,
    }
}

/// Returns a UTF-8 character-boundary-safe slice of `lower_text` around `[match_start, match_end]`.
pub(super) fn sentence_context_window(
    lower_text: &str,
    match_start: usize,
    match_end: usize,
    radius: usize,
) -> &str {
    let bytes = lower_text.as_bytes();
    let safe_start = floor_char_boundary(lower_text, match_start);
    let safe_end = ceil_char_boundary(lower_text, match_end).max(safe_start);

    let mut start_ctx = floor_char_boundary(lower_text, safe_start.saturating_sub(radius));
    for idx in (start_ctx..safe_start).rev() {
        if is_sentence_boundary_char(bytes, idx) {
            start_ctx = ceil_char_boundary(lower_text, idx + 1);
            break;
        }
    }

    let mut end_ctx = ceil_char_boundary(
        lower_text,
        safe_end.saturating_add(radius).min(lower_text.len()),
    );
    for idx in safe_end..end_ctx {
        if is_sentence_boundary_char(bytes, idx) {
            end_ctx = floor_char_boundary(lower_text, idx);
            break;
        }
    }

    &lower_text[start_ctx..end_ctx]
}

/// Extracts all voltage references from text and normalizes them to Volts (f64).
pub fn extract_voltages_volts(text: &str) -> Vec<(f64, usize, usize, String)> {
    let mut results = Vec::new();

    for cap in MV_PATTERN.iter().flat_map(|re| re.captures_iter(text)) {
        if let Some(m) = cap.get(0)
            && let Some(num_match) = cap.get(1)
        {
            let num_str = num_match.as_str().replace(',', ".");
            if let Ok(num) = num_str.parse::<f64>() {
                results.push((
                    num / 1000.0,
                    m.start(),
                    m.end(),
                    m.as_str().trim().to_string(),
                ));
            }
        }
    }

    for cap in RKM_PATTERN.iter().flat_map(|re| re.captures_iter(text)) {
        if let Some(m) = cap.get(0)
            && let (Some(major), Some(minor)) = (cap.get(1), cap.get(2))
        {
            let formatted = format!("{}.{}", major.as_str(), minor.as_str());
            if let Ok(val) = formatted.parse::<f64>() {
                results.push((val, m.start(), m.end(), m.as_str().trim().to_string()));
            }
        }
    }

    for cap in STD_PATTERN.iter().flat_map(|re| re.captures_iter(text)) {
        if let Some(m) = cap.get(0) {
            let start = m.start();
            let end = m.end();
            if results.iter().any(|(_, s, e, _)| *s < end && *e > start) {
                continue;
            }
            if let Some(num_match) = cap.get(1) {
                let num_str = num_match.as_str().replace(',', ".");
                if let Ok(val) = num_str.parse::<f64>() {
                    results.push((val, start, end, m.as_str().trim().to_string()));
                }
            }
        }
    }

    results
}
