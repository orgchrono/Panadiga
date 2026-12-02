//! Pure wire codecs and formatting helpers for interactive SC0 Bridge sessions.

use crate::commands::error::{IpcResult, PanadigaIpcError};

const MAX_JIG_HOLD_MS: u16 = 60_000;

/// Closed algebraic data type for `BRIDGE` boot modes (prevents CDC command injection).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sc0BridgeBootMode {
    Passive,
    Normal,
    NoPull,
    Jig(Option<u16>),
}

impl Sc0BridgeBootMode {
    /// Formats the canonical single-line `BRIDGE` command for the Pico CLI.
    #[must_use]
    pub fn format_bridge_command(&self, baud: u32) -> String {
        match self {
            Self::Passive => format!("BRIDGE {baud}\r\n"),
            Self::Normal => format!("BRIDGE {baud} NORMAL\r\n"),
            Self::NoPull => format!("BRIDGE {baud} NOPULL\r\n"),
            Self::Jig(None) => format!("BRIDGE {baud} JIG\r\n"),
            Self::Jig(Some(ms)) => format!("BRIDGE {baud} JIG:{ms}\r\n"),
        }
    }

    /// Canonical normalized label stored in `Sc0BridgeStatusDto`.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::Passive => "PASSIVE".to_string(),
            Self::Normal => "NORMAL".to_string(),
            Self::NoPull => "NOPULL".to_string(),
            Self::Jig(None) => "JIG".to_string(),
            Self::Jig(Some(ms)) => format!("JIG:{ms}"),
        }
    }
}

/// Strictly parses `boot_mode` into a closed `Sc0BridgeBootMode`, rejecting CR/LF or unknown tokens.
pub fn parse_sc0_bridge_boot_mode(raw: Option<&str>) -> IpcResult<Sc0BridgeBootMode> {
    let trimmed = raw.unwrap_or_default().trim();
    if trimmed.is_empty() {
        return Ok(Sc0BridgeBootMode::Passive);
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(PanadigaIpcError::validation(
            "bootMode SC0 Bridge inválido: caracteres de controle ou espaços não são permitidos.",
        ));
    }
    let upper = trimmed.to_ascii_uppercase();
    match upper.as_str() {
        "PASSIVE" => Ok(Sc0BridgeBootMode::Passive),
        "NORMAL" => Ok(Sc0BridgeBootMode::Normal),
        "NOPULL" => Ok(Sc0BridgeBootMode::NoPull),
        "JIG" => Ok(Sc0BridgeBootMode::Jig(None)),
        _ => {
            if let Some(ms_raw) = upper.strip_prefix("JIG:") {
                let ms: u16 = ms_raw.parse().map_err(|_| {
                    PanadigaIpcError::validation(format!(
                        "Duração JIG inválida em bootMode: '{trimmed}'"
                    ))
                })?;
                if ms == 0 || ms > MAX_JIG_HOLD_MS {
                    return Err(PanadigaIpcError::validation(format!(
                        "Duração JIG fora da faixa segura (1..={MAX_JIG_HOLD_MS} ms): '{trimmed}'"
                    )));
                }
                return Ok(Sc0BridgeBootMode::Jig(Some(ms)));
            }
            Err(PanadigaIpcError::validation(format!(
                "bootMode SC0 Bridge desconhecido: '{trimmed}'. Use PASSIVE, NORMAL, NOPULL, JIG ou JIG:<ms>."
            )))
        }
    }
}

/// Formats arbitrary bytes as uppercase space-separated hex octets.
pub(super) fn bytes_to_hex_spaced(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Pure encoder converting UI Bridge inputs (`text`, `line`, `hex`, `rsp`) into raw wire bytes.
pub fn encode_bridge_input(input_mode: &str, payload: &str) -> IpcResult<Vec<u8>> {
    let mode = input_mode.trim().to_ascii_lowercase();
    let encoded = match mode.as_str() {
        "text" | "raw" => payload.as_bytes().to_vec(),
        "line" | "cmd" => {
            let trimmed = payload.trim_end_matches(['\r', '\n']);
            let mut out = trimmed.as_bytes().to_vec();
            out.push(b'\r');
            out
        }
        "hex" => decode_hex_payload(payload)?,
        "rsp" => {
            let trimmed = payload.trim();
            if trimmed.is_empty() {
                return Err(PanadigaIpcError::validation("Payload RSP vazio."));
            }
            let csum: u8 = panadiga_core::pico::rsp_checksum(trimmed.as_bytes());
            format!("${}#{:02x}", trimmed, csum).into_bytes()
        }
        other => {
            return Err(PanadigaIpcError::validation(format!(
                "Modo de entrada SC0 Bridge desconhecido: '{}'",
                other
            )));
        }
    };
    if encoded != b"~~~" && encoded.windows(3).any(|w| w == b"~~~") {
        return Err(PanadigaIpcError::validation(
            "Payload SC0 Bridge bloqueado: sequência de escape '~~~' combinada com dados adicionais pode escapar para a CLI PICO>.",
        ));
    }
    Ok(encoded)
}

fn decode_hex_payload(raw_hex: &str) -> IpcResult<Vec<u8>> {
    let cleaned: String = raw_hex
        .split_whitespace()
        .map(|tok| tok.trim_start_matches("0x").trim_start_matches("0X"))
        .collect::<Vec<_>>()
        .join("")
        .chars()
        .filter(|c| !matches!(c, ':' | '-' | ',' | '_'))
        .collect();

    if !cleaned.is_ascii() || cleaned.is_empty() || !cleaned.len().is_multiple_of(2) {
        return Err(PanadigaIpcError::validation(format!(
            "Hexadecimal inválido (comprimento ímpar, vazio ou não-ASCII): '{}'",
            raw_hex
        )));
    }
    let mut bytes = Vec::with_capacity(cleaned.len() / 2);
    for idx in (0..cleaned.len()).step_by(2) {
        let byte = u8::from_str_radix(&cleaned[idx..idx + 2], 16).map_err(|_| {
            PanadigaIpcError::validation(format!("Dígito hexadecimal inválido em '{}'", raw_hex))
        })?;
        bytes.push(byte);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::{Sc0BridgeBootMode, encode_bridge_input, parse_sc0_bridge_boot_mode};

    #[test]
    fn encodes_line_hex_and_rsp_frames_cleanly() {
        assert_eq!(encode_bridge_input("line", "PASS").unwrap(), b"PASS\r");
        assert_eq!(
            encode_bridge_input("hex", "0x15 0E:04:02").unwrap(),
            vec![0x15, 0x0E, 0x04, 0x02]
        );
        assert_eq!(encode_bridge_input("rsp", "g").unwrap(), b"$g#67");
        assert_eq!(encode_bridge_input("rsp", "Z0").unwrap(), b"$Z0#8a");
        assert_eq!(encode_bridge_input("text", "~~~").unwrap(), b"~~~");
        assert!(encode_bridge_input("hex", "ABC").is_err());
    }

    #[test]
    fn rejects_sc0_bridge_boot_mode_injection_and_escape_tail_smuggling() {
        assert_eq!(
            parse_sc0_bridge_boot_mode(None).unwrap(),
            Sc0BridgeBootMode::Passive
        );
        assert_eq!(
            parse_sc0_bridge_boot_mode(Some(" jig:350 ")).unwrap(),
            Sc0BridgeBootMode::Jig(Some(350))
        );
        assert!(parse_sc0_bridge_boot_mode(Some("NORMAL\r\nBOOTSEL")).is_err());
        assert!(parse_sc0_bridge_boot_mode(Some("PASSIVE\nJOB")).is_err());
        assert!(parse_sc0_bridge_boot_mode(Some("JIG:0")).is_err());
        assert!(parse_sc0_bridge_boot_mode(Some("JIG:99999")).is_err());
        assert!(parse_sc0_bridge_boot_mode(Some("FAST_WRITE")).is_err());

        assert!(encode_bridge_input("text", "~~~\r\nBOOTSEL\r\n").is_err());
        assert!(encode_bridge_input("line", "~~~").is_err());
        assert!(encode_bridge_input("hex", "7E7E7E0D0A424F4F5453454C0D0A").is_err());
    }
}
