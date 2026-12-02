//! Dedicated background worker thread for the SC0 UART bridge.

use std::io::{Read, Write};
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

use crate::state::format_utc_hms;

use super::codec::bytes_to_hex_spaced;
use super::controller::{BridgeWorkerMsg, Sc0BridgeController, Sc0BridgeDataEvent};

pub(super) fn emit_bridge_event(
    app: &AppHandle,
    stream: &str,
    bytes: &[u8],
    text_override: Option<&str>,
) {
    let text = text_override
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| String::from_utf8_lossy(bytes).into_owned());
    let payload = Sc0BridgeDataEvent {
        stream: stream.to_string(),
        text,
        hex: bytes_to_hex_spaced(bytes),
        bytes: bytes.to_vec(),
        timestamp: format_utc_hms(),
    };
    let _ = app.emit(crate::commands::constants::EVENT_PICO_BRIDGE_DATA, payload);
}

/// Pure cross-chunk scanner tracking `'~~~'` escapes and detecting trailing CLI bytes.
pub(super) fn scan_bridge_tx_for_escape_tail(prev_tildes: u8, bytes: &[u8]) -> (u8, bool, bool) {
    let mut run = prev_tildes;
    let mut saw_escape = false;
    for &b in bytes {
        if saw_escape {
            return (run, true, true);
        }
        if b == b'~' {
            run = run.saturating_add(1);
            if run >= 3 {
                saw_escape = true;
                run = 0;
            }
        } else {
            run = 0;
        }
    }
    (run, saw_escape, false)
}

pub(super) fn run_bridge_worker(
    ctrl: Sc0BridgeController,
    app: AppHandle,
    mut port: Box<dyn serialport::SerialPort>,
    rx_chan: Receiver<BridgeWorkerMsg>,
) {
    let mut buf = [0u8; 512];
    let mut stop_requested = false;
    let mut escape_sent = false;
    let mut saw_bridge_res = false;
    let mut saw_dropout = false;
    let mut trailing_tildes: u8 = 0;
    let mut rx_tail = Vec::<u8>::with_capacity(256);

    loop {
        if stop_requested {
            while rx_chan.try_recv().is_ok() {}
        } else {
            while let Ok(msg) = rx_chan.try_recv() {
                match msg {
                    BridgeWorkerMsg::Data(bytes) => {
                        let (next_tildes, saw_escape, has_escape_tail) =
                            scan_bridge_tx_for_escape_tail(trailing_tildes, &bytes);
                        trailing_tildes = next_tildes;
                        if has_escape_tail {
                            let err_msg = "TX Bridge bloqueado: sequência '~~~' com bytes adicionais recusada.";
                            ctrl.update_status(|st| {
                                st.last_event = err_msg.to_string();
                            });
                            emit_bridge_event(&app, "sys", b"", Some(err_msg));
                            stop_requested = true;
                            break;
                        }
                        if let Err(err) = port.write_all(&bytes) {
                            ctrl.update_status(|st| {
                                st.last_event = format!("Erro TX Bridge: {}", err);
                            });
                            stop_requested = true;
                            break;
                        }
                        let _ = port.flush();
                        let sent_len = bytes.len() as u64;
                        ctrl.update_status(|st| {
                            st.bytes_tx += sent_len;
                            st.last_event = format!("TX {} bytes para SC0", sent_len);
                        });
                        emit_bridge_event(&app, "tx", &bytes, None);
                        if saw_escape {
                            escape_sent = true;
                            stop_requested = true;
                            break;
                        }
                    }
                    BridgeWorkerMsg::StopAndExit => {
                        let _ = port.write_all(b"~~~");
                        let _ = port.flush();
                        emit_bridge_event(&app, "tx", b"~~~", Some("~~~ (exit BRIDGE)"));
                        escape_sent = true;
                        stop_requested = true;
                        break;
                    }
                }
            }
            if stop_requested {
                while rx_chan.try_recv().is_ok() {}
            }
        }

        match port.read(&mut buf) {
            Ok(n) if n > 0 => {
                let slice = &buf[..n];
                ctrl.update_status(|st| {
                    st.bytes_rx += n as u64;
                });
                emit_bridge_event(&app, "rx", slice, None);
                let (chunk_dropout, chunk_res) = scan_bridge_rx_markers(&mut rx_tail, slice);
                if chunk_dropout {
                    saw_dropout = true;
                }
                if chunk_res {
                    saw_bridge_res = true;
                    break;
                }
            }
            Ok(_) => {
                if stop_requested {
                    break;
                }
                thread::sleep(Duration::from_millis(5));
            }
            Err(ref e) if crate::pico::is_transient_io_error(e) => {
                if stop_requested {
                    break;
                }
            }
            Err(_) => break,
        }
    }

    if !saw_bridge_res && !escape_sent {
        let _ = port.write_all(b"~~~");
        let _ = port.flush();
        thread::sleep(Duration::from_millis(60));
    }
    let _ = port.write_all(b"\r\nISOLATE\r\n");
    let _ = port.flush();
    drop(port);

    let end_msg = if saw_dropout {
        "Ponte SC0 abortada por queda NSW5V (EDROPOUT); P7501 isolado em Hi-Z."
    } else {
        "Ponte SC0 encerrada e P7501 isolado em Hi-Z (~~~ + ISOLATE)."
    };
    ctrl.set_active(false);
    ctrl.update_status(|st| {
        st.running = false;
        st.last_event = end_msg.to_string();
    });
    emit_bridge_event(&app, "sys", b"", Some(end_msg));
}

fn scan_bridge_rx_markers(tail: &mut Vec<u8>, chunk: &[u8]) -> (bool, bool) {
    const MAX_TAIL_BYTES: usize = 128;
    tail.extend_from_slice(chunk);
    let text = String::from_utf8_lossy(tail);
    let saw_dropout = text.contains("EDROPOUT") || text.contains("NSW5V_DROPOUT");
    let saw_bridge_res = text.contains("BRIDGE: OK")
        || text.contains("BRIDGE: ERROR")
        || text.contains("BRIDGE: ERR")
        || text.contains("@PICO_RES cmd=BRIDGE")
        || text.contains("@P7501_RES cmd=BRIDGE");
    if tail.len() > MAX_TAIL_BYTES {
        let drop_n = tail.len() - MAX_TAIL_BYTES;
        tail.drain(..drop_n);
    }
    (saw_dropout, saw_bridge_res)
}

#[cfg(test)]
mod tests {
    use super::{scan_bridge_rx_markers, scan_bridge_tx_for_escape_tail};

    #[test]
    fn blocks_split_chunk_tilde_escape_with_trailing_cli_payload() {
        let (t1, saw1, bad1) = scan_bridge_tx_for_escape_tail(0, b"~~");
        assert!(!saw1);
        assert!(!bad1);
        assert_eq!(t1, 2);

        let (t2, saw2, bad2) = scan_bridge_tx_for_escape_tail(t1, b"~");
        assert!(saw2);
        assert!(!bad2);
        assert_eq!(t2, 0);

        let (_t3, saw3, bad3) = scan_bridge_tx_for_escape_tail(t1, b"~\r\nBOOTSEL\r\n");
        assert!(saw3);
        assert!(bad3);

        let (t4, saw4, bad4) = scan_bridge_tx_for_escape_tail(0, b"~~~");
        assert!(saw4);
        assert!(!bad4);
        assert_eq!(t4, 0);

        let (t5, saw5, bad5) = scan_bridge_tx_for_escape_tail(0, b"abc~~~");
        assert!(saw5);
        assert!(!bad5);
        assert_eq!(t5, 0);

        let (t6, saw6, bad6) = scan_bridge_tx_for_escape_tail(0, b"~~a~");
        assert!(!saw6);
        assert!(!bad6);
        assert_eq!(t6, 1);
    }

    #[test]
    fn detects_bridge_res_and_dropout_split_across_rx_chunks() {
        let mut tail = Vec::new();
        let padding = vec![b'X'; 120];
        assert_eq!(scan_bridge_rx_markers(&mut tail, &padding), (false, false));
        assert_eq!(
            scan_bridge_rx_markers(&mut tail, b"BRIDGE: E"),
            (false, false)
        );
        assert_eq!(scan_bridge_rx_markers(&mut tail, b"RROR"), (false, true));

        tail.clear();
        assert_eq!(scan_bridge_rx_markers(&mut tail, b"EDROP"), (false, false));
        assert_eq!(scan_bridge_rx_markers(&mut tail, b"OUT"), (true, false));
    }
}
