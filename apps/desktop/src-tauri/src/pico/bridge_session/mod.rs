//! Bidirectional Live USB-CDC <-> P7501 SC0 Bridge Session Manager.
//!
//! Spawns a dedicated serial reader/writer worker while the Pico executes
//! `BRIDGE [baud] [NORMAL|JIG[:ms]|NOPULL]`, streaming raw bytes/ASCII/hex live to
//! the desktop UI (`pico://bridge-data`) and cleanly terminating via `'~~~'`.

pub mod codec;
mod controller;
mod worker;

pub use codec::encode_bridge_input;
pub use controller::{Sc0BridgeController, Sc0BridgeDataEvent, Sc0BridgeStatusDto};

use std::io::{Read, Write};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};
use tauri::AppHandle;

use crate::commands::error::{IpcResult, PanadigaIpcError};
use crate::state::PanadigaBackendState;

use super::types::{extract_port_name, reject_mock_port};
use controller::{ActiveSc0Bridge, BridgeWorkerMsg};
use worker::{emit_bridge_event, run_bridge_worker};

/// Returns the current SC0 bridge status snapshot from Tauri-managed runtime state.
pub fn get_sc0_bridge_status_dto(backend: &PanadigaBackendState) -> Sc0BridgeStatusDto {
    backend.sc0_bridge.status_snapshot()
}

/// Opens USB CDC and spawns the dedicated bidirectional SC0 UART bridge worker thread.
pub fn start_sc0_bridge_session(
    backend: &PanadigaBackendState,
    app: AppHandle,
    port_name: String,
    baud_rate: Option<u32>,
    boot_mode: Option<String>,
) -> IpcResult<Sc0BridgeStatusDto> {
    let mut clean_port = extract_port_name(&port_name);
    if clean_port.is_empty() || clean_port.eq_ignore_ascii_case("AUTO") {
        let detected = super::serial::list_pico_serial_ports()?;
        let first = detected.first().ok_or_else(|| {
            PanadigaIpcError::serial(
                "Nenhuma porta serial Pico detectada. Conecte o Raspberry Pi Pico via USB e clique em Atualizar Portas.",
            )
        })?;
        clean_port = extract_port_name(first);
    }
    reject_mock_port(&clean_port)?;
    if backend.gdb_bridge.is_active() {
        return Err(PanadigaIpcError::serial(
            "Porta ocupada pela Ponte GDB RSP ativa.",
        ));
    }
    if backend.sc0_bridge.is_active() {
        let _ = stop_sc0_bridge_session(backend);
    }

    let baud = baud_rate.unwrap_or(115_200).clamp(1200, 460_800);
    let parsed_boot = codec::parse_sc0_bridge_boot_mode(boot_mode.as_deref())?;
    let cmd = parsed_boot.format_bridge_command(baud);

    if !backend.sc0_bridge.try_acquire_active() {
        return Err(PanadigaIpcError::serial(
            "Sessão SC0 Bridge concorrente já em inicialização ou ativa.",
        ));
    }

    let open_res = (|| -> IpcResult<(Box<dyn serialport::SerialPort>, Vec<u8>)> {
        if backend.gdb_bridge.is_active() {
            return Err(PanadigaIpcError::serial(
                "Porta ocupada pela Ponte GDB RSP ativa.",
            ));
        }
        backend.serial.with_lock(|| {
            let mut p =
                panadiga_core::pico::cdc::open_cdc(&clean_port, 115_200, Duration::from_millis(25))
                    .map_err(|e| {
                        PanadigaIpcError::serial(format!(
                            "Falha ao abrir porta {} para SC0 Bridge: {}",
                            clean_port, e
                        ))
                    })?;
            p.write_all(cmd.as_bytes()).map_err(|e| {
                PanadigaIpcError::serial(format!(
                    "Falha ao iniciar BRIDGE na porta {}: {}",
                    clean_port, e
                ))
            })?;
            let _ = p.flush();
            let banner = wait_for_sc0_bridge_banner(&mut *p)?;
            Ok::<_, PanadigaIpcError>((p, banner))
        })
    })();

    let (port, banner_rx) = match open_res {
        Ok(res) => res,
        Err(err) => {
            backend.sc0_bridge.set_active(false);
            return Err(err);
        }
    };

    let (tx, rx) = mpsc::sync_channel(256);

    let initial_status = Sc0BridgeStatusDto {
        running: true,
        port_name: clean_port.clone(),
        baud_rate: baud,
        boot_mode: parsed_boot.label(),
        bytes_rx: banner_rx.len() as u64,
        bytes_tx: 0,
        last_event: format!(
            "BRIDGE {} 8N1 ativa em {} (~~~ para sair)",
            baud, clean_port
        ),
    };
    backend.sc0_bridge.replace_status(initial_status.clone());
    emit_bridge_event(&app, "sys", b"", Some(&initial_status.last_event));
    if !banner_rx.is_empty() {
        emit_bridge_event(&app, "rx", &banner_rx, None);
    }

    let worker_ctrl = backend.sc0_bridge.clone();
    let handle = thread::spawn(move || run_bridge_worker(worker_ctrl, app, port, rx));
    backend.sc0_bridge.set_session(ActiveSc0Bridge {
        tx,
        join: Some(handle),
    });

    Ok(initial_status)
}

fn wait_for_sc0_bridge_banner<R: Read + Write + ?Sized>(port: &mut R) -> IpcResult<Vec<u8>> {
    const MAX_BANNER_BYTES: usize = 4096;
    let deadline = Instant::now() + Duration::from_millis(900);
    let mut acc = Vec::<u8>::with_capacity(256);
    let mut buf = [0u8; 256];

    while Instant::now() < deadline {
        match port.read(&mut buf) {
            Ok(n) if n > 0 => {
                let take = n.min(MAX_BANNER_BYTES.saturating_sub(acc.len()));
                acc.extend_from_slice(&buf[..take]);
                let lossy = String::from_utf8_lossy(&acc);
                if lossy.contains("BRIDGE: ERROR")
                    || lossy.contains("BRIDGE: ERR")
                    || lossy.contains("EDROPOUT")
                    || lossy.contains("NSW5V_DROPOUT")
                {
                    let _ = port.write_all(b"~~~\r\nISOLATE\r\n");
                    let _ = port.flush();
                    return Err(PanadigaIpcError::serial(format!(
                        "Pico recusou/abortou SC0 Bridge durante inicialização: {}",
                        lossy.trim()
                    )));
                }
                if lossy.contains("[BRIDGE]") {
                    return Ok(acc);
                }
                if acc.len() >= MAX_BANNER_BYTES {
                    break;
                }
            }
            Ok(_) => thread::sleep(Duration::from_millis(5)),
            Err(ref e) if crate::pico::is_transient_io_error(e) => {
                thread::sleep(Duration::from_millis(5));
            }
            Err(err) => {
                return Err(PanadigaIpcError::serial(format!(
                    "Falha serial aguardando confirmação [BRIDGE]: {err}"
                )));
            }
        }
    }

    let _ = port.write_all(b"~~~\r\nISOLATE\r\n");
    let _ = port.flush();
    Err(PanadigaIpcError::serial(
        "Timeout aguardando banner [BRIDGE] do Pico; sessão não ativada.",
    ))
}

/// Encodes and enqueues payload bytes to the active SC0 bridge worker channel.
pub fn send_sc0_bridge_input(
    backend: &PanadigaBackendState,
    input_mode: String,
    payload: String,
) -> IpcResult<usize> {
    if !backend.sc0_bridge.is_active() {
        return Err(PanadigaIpcError::serial(
            "Nenhuma sessão SC0 Bridge ativa. Inicie a ponte antes de transmitir.",
        ));
    }
    let bytes = encode_bridge_input(&input_mode, &payload)?;
    let byte_len = bytes.len();
    let tx = backend
        .sc0_bridge
        .sender()
        .ok_or_else(|| PanadigaIpcError::serial("Canal da sessão SC0 Bridge indisponível."))?;
    tx.send(BridgeWorkerMsg::Data(bytes))
        .map_err(|_| PanadigaIpcError::serial("Worker SC0 Bridge já encerrado."))?;
    Ok(byte_len)
}

/// Sends `~~~` exit sequence, joins the SC0 worker thread, and releases serial ownership.
pub fn stop_sc0_bridge_session(backend: &PanadigaBackendState) -> IpcResult<Sc0BridgeStatusDto> {
    if let Some(mut session) = backend.sc0_bridge.take_session() {
        let _ = session.tx.send(BridgeWorkerMsg::StopAndExit);
        if let Some(handle) = session.join.take() {
            let _ = handle.join();
        }
    }
    backend.sc0_bridge.set_active(false);
    Ok(get_sc0_bridge_status_dto(backend))
}
