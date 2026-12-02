//! Diagnostic result DTOs and SSOT command composition/validation.

use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::commands::constants::{
    DIAG_DURATION_SLACK_MS, DIAG_MAX_TIMEOUT_MS, DIAG_MIN_TIMEOUT_MS, VALID_BREAK_IN_MODES,
    VALID_FLASH_SIZE_ARGS, VALID_LED_MODE_ARGS, VARIABLE_DURATION_COMMANDS,
};
use crate::commands::dto::build_hardware_ssot_spec;
use crate::commands::error::{IpcResult, PanadigaIpcError};

pub use panadiga_core::pico::diag_rows::{
    BusTransitionRowSpec as BusTransitionRowDto, DumpWordRowSpec as DumpWordRowDto,
    PincheckRowSpec as PincheckRowDto,
};
use panadiga_core::pico::protocol::PicoBootClassFrame;

/// Semantic boot stage or watchdog finding extracted from diagnostic output.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticFindingDto {
    pub code: String,
    pub severity: String,
    pub summary: String,
    pub detail: String,
}

/// Structured result of running any granular Pico firmware diagnostic command.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PicoDiagnosticResultDto {
    pub command_id: String,
    pub raw_command: String,
    pub success: bool,
    pub elapsed_ms: u64,
    pub summary: String,
    pub raw_output: String,
    pub vdd_volts: Option<f32>,
    pub detected_flash_mb: Option<u32>,
    pub xreset_rise_us: Option<String>,
    pub pincheck_rows: Vec<PincheckRowDto>,
    pub transition_rows: Vec<BusTransitionRowDto>,
    pub dump_rows: Vec<DumpWordRowDto>,
    pub captured_bytes: Option<u32>,
    pub findings: Vec<DiagnosticFindingDto>,
    #[serde(default)]
    pub protocol_code: Option<String>,
    #[serde(default)]
    pub protocol_elapsed_us: Option<u64>,
    #[serde(default)]
    pub ident_model: Option<String>,
    #[serde(default)]
    pub ident_flash: Option<String>,
    #[serde(default)]
    pub ident_loader: Option<String>,
    #[serde(default)]
    pub progress_steps: Vec<String>,
    #[serde(default)]
    pub wire_events: Vec<String>,
    #[serde(default)]
    pub boot_class: Option<PicoBootClassFrame>,
}

/// Validates command ID & optional argument against SSOT catalog, interactive safety barriers
/// (`0xC000100C`, IPL `SA0..SA10`, `CONFIRM_UPPER_NOR`, UART tunnel writes), and CDC injection.
pub fn compose_and_validate_diagnostic_command(
    command_id: &str,
    arg: Option<&str>,
) -> IpcResult<(String, String, Duration)> {
    let normalized = command_id.trim().to_ascii_uppercase();
    let spec = build_hardware_ssot_spec();
    let entry = spec
        .pico_commands
        .iter()
        .find(|c| c.id == normalized)
        .ok_or_else(|| {
            PanadigaIpcError::validation(format!(
                "Comando diagnóstico desconhecido: '{}'",
                command_id
            ))
        })?;

    let clean_arg = arg
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            if s.chars().any(|c| c == '\r' || c == '\n' || c.is_control()) {
                return Err(PanadigaIpcError::validation(
                    "Argumento contém caracteres de controle inválidos.",
                ));
            }
            Ok(s)
        })
        .transpose()?;

    // Enforce bounded parameter formats for critical commands
    if normalized == "BREAK_IN" {
        if let Some(m) = clean_arg
            && !VALID_BREAK_IN_MODES.contains(&m)
        {
            return Err(PanadigaIpcError::validation(format!(
                "Modo Break-In inválido '{}': use 0, 1, 2 ou 3.",
                m
            )));
        }
    } else if normalized == "FLASH_SIZE" {
        if let Some(sz) = clean_arg
            && !VALID_FLASH_SIZE_ARGS.contains(&sz)
        {
            return Err(PanadigaIpcError::validation(format!(
                "Tamanho Flash inválido '{}': use 2, 4, 8 ou 16.",
                sz
            )));
        }
    } else if normalized == "LED"
        && let Some(mode) = clean_arg
    {
        let upper = mode.to_ascii_uppercase();
        if !VALID_LED_MODE_ARGS.contains(&upper.as_str()) {
            return Err(PanadigaIpcError::validation(
                "Modo LED inválido: use IDLE, ACTIVE, GDB, FAULT, OFF, AUTO ou STATUS.",
            ));
        }
    }

    let raw_cmd = match clean_arg {
        Some(a) => format!("{} {}", normalized, a),
        None => normalized.clone(),
    };
    let validated_upper = panadiga_core::pico::validate_interactive_pico_command(&raw_cmd)
        .map_err(|e| PanadigaIpcError::validation(e.to_string()))?;

    // Scale wait window dynamically for variable-duration captures
    let mut timeout_ms = entry.timeout_ms;
    if VARIABLE_DURATION_COMMANDS.contains(&normalized.as_str())
        && let Some(first_tok) = clean_arg.and_then(|s| s.split_whitespace().next())
        && let Ok(ms) = first_tok.parse::<u64>()
    {
        timeout_ms = ms
            .saturating_add(DIAG_DURATION_SLACK_MS)
            .clamp(DIAG_MIN_TIMEOUT_MS, DIAG_MAX_TIMEOUT_MS);
    }

    Ok((raw_cmd, validated_upper, Duration::from_millis(timeout_ms)))
}

/// Validates command ID & optional argument against SSOT catalog and safety barriers.
pub fn compose_diagnostic_command(
    command_id: &str,
    arg: Option<&str>,
) -> IpcResult<(String, Duration)> {
    let (_, validated_upper, timeout) = compose_and_validate_diagnostic_command(command_id, arg)?;
    Ok((validated_upper, timeout))
}

#[cfg(test)]
mod tests {
    use super::compose_and_validate_diagnostic_command;

    #[test]
    fn diagnostic_command_composer_blocks_lethal_mmio_and_ipl_writes() {
        assert!(compose_and_validate_diagnostic_command("DUMP", Some("0xC000100C 1")).is_err());
        assert!(
            compose_and_validate_diagnostic_command("FAST_WRITE", Some("0x80000000 00")).is_err()
        );
        assert!(
            compose_and_validate_diagnostic_command(
                "FAST_WRITE",
                Some("0x84000000 00 CONFIRM_UPPER_NOR")
            )
            .is_err()
        );
        assert!(compose_and_validate_diagnostic_command("UARTSEND", Some("E 84000000")).is_err());
        assert!(compose_and_validate_diagnostic_command("STATUS", None).is_ok());
        assert!(compose_and_validate_diagnostic_command("DUMP", Some("0x807F0000 16")).is_ok());
    }
}
