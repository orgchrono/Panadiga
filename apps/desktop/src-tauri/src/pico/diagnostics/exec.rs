//! USB CDC execution runner for validated Pico P7501 diagnostic commands.

use std::io::Write;
use std::time::{Duration, Instant};

use crate::commands::error::{IpcResult, PanadigaIpcError};
use crate::pico::serial::read_serial_response_complete;
use crate::pico::types::extract_port_name;
use crate::state::PanadigaBackendState;

use super::command::{PicoDiagnosticResultDto, compose_and_validate_diagnostic_command};
use super::parser::parse_diagnostic_output;

/// Executes a granular diagnostic command against the connected USB CDC Pico.
pub fn execute_diagnostic_on_port(
    backend: &PanadigaBackendState,
    port_name: &str,
    command_id: &str,
    arg: Option<&str>,
) -> IpcResult<PicoDiagnosticResultDto> {
    let (_, validated_upper, timeout) = compose_and_validate_diagnostic_command(command_id, arg)?;
    let clean = extract_port_name(port_name);
    let started = Instant::now();

    crate::pico::types::reject_mock_port(&clean)?;

    if clean.starts_with("BLE") || clean.starts_with("ANDROID-USB-OTG") {
        return Err(PanadigaIpcError::validation(
            "Comandos em modo BLE NUS / USB-OTG Android devem ser despachados diretamente pela camada móvel.",
        ));
    }

    backend.with_exclusive_serial(&clean, || {
        let mut port =
            panadiga_core::pico::cdc::open_cdc(&clean, 115_200, Duration::from_millis(4000))
                .map_err(|e| {
                    PanadigaIpcError::serial(format!("Falha ao abrir porta '{}': {}", clean, e))
                })?;

        let wire = format!("{}\r\n", validated_upper);
        port.write_all(wire.as_bytes()).map_err(|e| {
            PanadigaIpcError::serial(format!(
                "Falha ao enviar '{}' para Pico: {}",
                validated_upper, e
            ))
        })?;
        let _ = port.flush();

        let raw_out = read_serial_response_complete(&mut *port, timeout)?;
        let elapsed_ms = started.elapsed().as_millis() as u64;
        Ok(parse_diagnostic_output(
            command_id,
            &validated_upper,
            &raw_out,
            elapsed_ms,
        ))
    })
}
