//! Panasonic DMR-EH55 DIGA Suite - GDB Remote Serial Protocol (RSP) Bridge Controller
//!
//! Imperative shell managing the background TCP-to-Serial proxy thread,
//! client connection lifecycle, and AM34 shadow register file state.
//! Pure RSP framing and validation reside in `rsp_protocol.rs`.

mod controller;
mod session;

pub use controller::GdbBridgeController;

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use panadiga_core::constants::{AM34_FLASH_SIZE, DEFAULT_GDB_LISTEN_SOCKET};
use panadiga_core::pico::rsp_codec::normalize_flash_bytes;
use panadiga_core::ssot::HardwareProfileRegistry;

use crate::commands::error::{IpcResult, PanadigaIpcError};
use crate::state::PanadigaBackendState;

use super::types::{
    Am34RegisterState, GdbBridgeStatus, GdbPacketTelemetryEvent, extract_port_name,
};
use session::{handle_local_stub_session, handle_serial_session};

/// Retrieves all recorded GDB packet telemetry events from managed state.
pub fn get_gdb_telemetry(backend: &PanadigaBackendState) -> Vec<GdbPacketTelemetryEvent> {
    backend.gdb_bridge.telemetry_snapshot()
}

fn open_serial_gdb_target(
    backend: &PanadigaBackendState,
    clean_port: &str,
) -> IpcResult<(Option<Box<dyn serialport::SerialPort>>, String)> {
    if clean_port.eq_ignore_ascii_case("LOCAL_STUB") || clean_port.eq_ignore_ascii_case("LOCAL") {
        return Ok((None, "LOCAL_STUB (AM34)".to_string()));
    }
    super::types::reject_mock_port(clean_port)?;

    let serial = backend.serial.with_lock(|| {
        let mut p =
            panadiga_core::pico::cdc::open_cdc(clean_port, 115_200, Duration::from_millis(120))
                .map_err(|e| {
                    PanadigaIpcError::serial(format!(
                        "[GDB Bridge] Falha ao abrir porta serial física {}: {} (política fail-closed; passe 'LOCAL_STUB' explicitamente para emulação offline).",
                        clean_port, e
                    ))
                })?;
        enter_pico_gdb_mode(&mut *p);
        let _ = p.set_timeout(Duration::from_millis(50));
        Ok::<_, PanadigaIpcError>(p)
    })?;

    Ok((Some(serial), clean_port.to_string()))
}

fn enter_pico_gdb_mode(port: &mut dyn serialport::SerialPort) {
    let _ = port.write_all(b"\r\nGDB\r\n");
    let _ = port.flush();
    let mut drain_buf = [0u8; 512];
    let mut accumulated = String::new();
    for _ in 0..8 {
        match port.read(&mut drain_buf) {
            Ok(n) if n > 0 => {
                accumulated.push_str(&String::from_utf8_lossy(&drain_buf[..n]));
                if accumulated.contains("Auto-ready") {
                    break;
                }
            }
            _ => break,
        }
    }
}

fn resolve_target_flash_bytes(flash_bytes: Option<u64>, model_id: Option<&str>) -> IpcResult<u64> {
    if let Some(explicit) = flash_bytes {
        if matches!(
            explicit,
            0x0020_0000 | 0x0040_0000 | 0x0080_0000 | 0x0100_0000
        ) {
            return Ok(explicit);
        }
        return Err(PanadigaIpcError::validation(format!(
            "Capacidade NOR flash_bytes inválida ({explicit} B). Valores suportados: 2 MiB, 4 MiB, 8 MiB ou 16 MiB."
        )));
    }
    if let Some(model) = model_id.map(str::trim).filter(|s| !s.is_empty()) {
        let resolved = HardwareProfileRegistry::builtin()
            .resolve_model(model)
            .map_err(|e| {
                PanadigaIpcError::validation(format!(
                    "Modelo '{model}' não encontrado no registro SSOT para GDB bridge: {e}"
                ))
            })?;
        return Ok(resolved
            .flash_chip
            .map(|f| normalize_flash_bytes(u64::from(f.total_bytes)))
            .unwrap_or(AM34_FLASH_SIZE as u64));
    }
    Ok(AM34_FLASH_SIZE as u64)
}

/// Starts the GDB TCP-to-Serial bridge server (default 8 MiB AM34 NOR) in a background thread.
pub fn start_gdb_bridge(
    backend: &PanadigaBackendState,
    port_name: String,
    listen_addr: String,
) -> IpcResult<GdbBridgeStatus> {
    start_gdb_bridge_with_options(backend, port_name, listen_addr, None, None)
}

/// Starts the GDB TCP-to-Serial bridge server with optional NOR `flash_bytes` or `model_id` resolution.
pub fn start_gdb_bridge_with_options(
    backend: &PanadigaBackendState,
    port_name: String,
    listen_addr: String,
    flash_bytes: Option<u64>,
    model_id: Option<String>,
) -> IpcResult<GdbBridgeStatus> {
    if backend.sc0_bridge.is_active() {
        return Err(PanadigaIpcError::serial(
            "Porta ocupada pela sessão SC0 Bridge ativa.",
        ));
    }
    let ctrl = &backend.gdb_bridge;
    if !ctrl.try_acquire_running() {
        return get_gdb_bridge_status(backend);
    }

    let init = (|| -> IpcResult<_> {
        let resolved_flash_bytes = resolve_target_flash_bytes(flash_bytes, model_id.as_deref())?;

        let mut clean_port = extract_port_name(&port_name);
        if clean_port.is_empty() || clean_port.eq_ignore_ascii_case("AUTO") {
            clean_port = super::serial::list_pico_serial_ports()
                .ok()
                .and_then(|ports| ports.into_iter().next())
                .map(|p| extract_port_name(&p))
                .unwrap_or_else(|| "LOCAL_STUB".to_string());
        }

        let addr = if listen_addr.trim().is_empty() {
            DEFAULT_GDB_LISTEN_SOCKET.to_string()
        } else {
            listen_addr.trim().to_string()
        };
        let validated_addr = panadiga_core::pico::rsp_codec::parse_loopback_socket_addr(&addr)
            .map_err(|e| {
                PanadigaIpcError::validation(format!(
                    "Endereço de escuta GDB inválido (exigido loopback): {e}"
                ))
            })?;

        if backend.sc0_bridge.is_active() {
            return Err(PanadigaIpcError::serial(
                "Porta ocupada pela sessão SC0 Bridge ativa.",
            ));
        }
        let listener = TcpListener::bind(validated_addr).map_err(|e| {
            PanadigaIpcError::serial(format!(
                "Falha ao abrir porta TCP GDB {}: {}. Verifique se outra instância do GDB/Ghidra não está utilizando esta porta.",
                validated_addr, e
            ))
        })?;
        let _ = listener.set_nonblocking(true);

        let (maybe_serial, active_mode_label) = open_serial_gdb_target(backend, &clean_port)?;
        Ok((
            resolved_flash_bytes,
            addr,
            listener,
            maybe_serial,
            active_mode_label,
        ))
    })();

    let (resolved_flash_bytes, addr, listener, mut maybe_serial, active_mode_label) = match init {
        Ok(val) => val,
        Err(err) => {
            ctrl.set_running(false);
            return Err(err);
        }
    };

    ctrl.clear_stop_requested();
    ctrl.reset_client_counters();
    ctrl.with_state(|st| {
        st.port_name = active_mode_label.clone();
        st.listen_addr = addr.clone();
        st.flash_bytes = resolved_flash_bytes;
        st.last_event = format!(
            "Ouvindo conexões GDB em {} [{} · {} MiB NOR]",
            addr,
            active_mode_label,
            resolved_flash_bytes / (1024 * 1024)
        );
    });

    let worker_ctrl = ctrl.clone();
    let handle = thread::spawn(move || {
        let running_flag = worker_ctrl.running_flag();
        let stop_flag = worker_ctrl.stop_requested_flag();
        let connected_flag = worker_ctrl.client_connected_flag();
        let count_flag = worker_ctrl.client_count_counter();

        while running_flag.load(Ordering::Acquire) && !stop_flag.load(Ordering::Acquire) {
            match listener.accept() {
                Ok((tcp_stream, _peer)) => {
                    connected_flag.store(true, Ordering::Release);
                    count_flag.fetch_add(1, Ordering::Relaxed);
                    if let Some(ref mut serial_port) = maybe_serial {
                        handle_serial_session(&worker_ctrl, tcp_stream, serial_port);
                        if running_flag.load(Ordering::Acquire)
                            && !stop_flag.load(Ordering::Acquire)
                        {
                            enter_pico_gdb_mode(&mut **serial_port);
                        }
                    } else {
                        handle_local_stub_session(&worker_ctrl, tcp_stream);
                    }
                    connected_flag.store(false, Ordering::Release);
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(50));
                }
                Err(_) => break,
            }
        }

        if let Some(ref mut serial_port) = maybe_serial {
            let _ = serial_port.write_all(b"+$D#44\r\n");
            let _ = serial_port.flush();
            let mut detach_drain = [0u8; 64];
            let _ = serial_port.read(&mut detach_drain);
        }
        drop(maybe_serial);
        running_flag.store(false, Ordering::Release);
    });

    ctrl.store_thread_handle(handle);
    get_gdb_bridge_status(backend)
}

/// Stops the GDB TCP-to-Serial bridge server cleanly via wakeup TCP dial and thread join.
pub fn stop_gdb_bridge(backend: &PanadigaBackendState) -> IpcResult<GdbBridgeStatus> {
    let ctrl = &backend.gdb_bridge;
    if !ctrl.is_active() {
        return get_gdb_bridge_status(backend);
    }

    ctrl.request_stop();
    ctrl.set_client_connected(false);

    let addr = ctrl.with_state(|st| st.listen_addr.clone());
    if let Ok(sock_addr) = addr
        .parse::<SocketAddr>()
        .or_else(|_| DEFAULT_GDB_LISTEN_SOCKET.parse::<SocketAddr>())
    {
        let _ = TcpStream::connect_timeout(&sock_addr, Duration::from_millis(100));
    }

    if let Some(h) = ctrl.take_thread_handle() {
        let _ = h.join();
    }
    ctrl.set_running(false);
    ctrl.clear_stop_requested();

    ctrl.with_state(|st| {
        st.last_event = "Servidor GDB finalizado".to_string();
    });
    get_gdb_bridge_status(backend)
}

/// Retrieves the current status and metrics of the GDB bridge.
pub fn get_gdb_bridge_status(backend: &PanadigaBackendState) -> IpcResult<GdbBridgeStatus> {
    Ok(backend.gdb_bridge.status_snapshot())
}

/// Retrieves the current AM34 register state.
pub fn get_am34_registers(backend: &PanadigaBackendState) -> IpcResult<Am34RegisterState> {
    Ok(backend.gdb_bridge.registers_snapshot())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_open_serial_gdb_target_is_fail_closed_for_real_ports() {
        let backend = PanadigaBackendState::new();

        let (stub_port, stub_label) =
            open_serial_gdb_target(&backend, "LOCAL_STUB").expect("LOCAL_STUB explicit opt-in");
        assert!(stub_port.is_none());
        assert_eq!(stub_label, "LOCAL_STUB (AM34)");

        let err = match open_serial_gdb_target(&backend, "COM254") {
            Ok(_) => panic!("nonexistent physical port COM254 must fail closed"),
            Err(err) => err,
        };
        let msg = err.to_string();
        assert!(msg.contains("COM254"), "msg={msg}");
        assert!(msg.contains("fail-closed"), "msg={msg}");
    }

    #[test]
    fn test_resolve_target_flash_bytes_supports_explicit_ssot_models_and_rejects_bad_sizes() {
        assert_eq!(
            resolve_target_flash_bytes(None, None).expect("default 8 MiB"),
            AM34_FLASH_SIZE as u64
        );
        assert_eq!(
            resolve_target_flash_bytes(Some(4 * 1024 * 1024), None).expect("explicit 4 MiB"),
            4 * 1024 * 1024
        );
        assert_eq!(
            resolve_target_flash_bytes(None, Some("DMR-EH55")).expect("EH55 resolves 8 MiB"),
            8 * 1024 * 1024
        );
        assert!(resolve_target_flash_bytes(Some(12345), None).is_err());
        assert!(resolve_target_flash_bytes(None, Some("nonexistent_model_xyz")).is_err());
    }
}
