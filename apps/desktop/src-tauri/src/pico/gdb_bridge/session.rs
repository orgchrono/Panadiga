//! TCP stream session handlers for the GDB RSP proxy (Local Stub vs USB CDC).

use std::io::{Read, Write};
use std::net::TcpStream;
use std::thread;
use std::time::Duration;

use panadiga_core::pico::rsp_codec::{
    MAX_RSP_ACCUM_BYTES, NorWritePolicy, build_nor_lock_frame, build_rsp_frame,
    filter_host_rsp_tcp_stream_for_flash, find_unescaped_rsp_hash,
};

use super::super::rsp_protocol::compute_mock_rsp_response_with_policy_and_flash;
use super::controller::GdbBridgeController;

enum InboundTcpChunk {
    Data(Vec<u8>),
    WouldBlock,
    Closed,
}

fn prepare_gdb_tcp_stream(tcp_stream: &mut TcpStream) {
    let _ = tcp_stream.set_nonblocking(false);
    let _ = tcp_stream.set_read_timeout(Some(Duration::from_millis(50)));
}

fn read_inbound_tcp_chunk(
    ctrl: &GdbBridgeController,
    tcp_stream: &mut TcpStream,
    buf: &mut [u8],
) -> InboundTcpChunk {
    match tcp_stream.read(buf) {
        Ok(0) => InboundTcpChunk::Closed,
        Ok(n) => {
            let slice = &buf[..n];
            let raw = String::from_utf8_lossy(slice).into_owned();
            ctrl.record_telemetry("INBOUND", &raw);
            InboundTcpChunk::Data(slice.to_vec())
        }
        Err(ref e) if crate::pico::is_transient_io_error(e) => InboundTcpChunk::WouldBlock,
        Err(_) => InboundTcpChunk::Closed,
    }
}

fn is_session_open(ctrl: &GdbBridgeController) -> bool {
    ctrl.is_active()
        && !ctrl.is_stop_requested()
        && ctrl
            .client_connected_flag()
            .load(std::sync::atomic::Ordering::Acquire)
}

pub(super) fn handle_local_stub_session(ctrl: &GdbBridgeController, mut tcp_stream: TcpStream) {
    prepare_gdb_tcp_stream(&mut tcp_stream);
    let mut t_buf = [0u8; 1024];
    let mut tcp_acc: Vec<u8> = Vec::new();
    let mut nor_policy = NorWritePolicy::NvramOnly;
    let flash_bytes = ctrl.flash_bytes_snapshot();

    while is_session_open(ctrl) {
        match read_inbound_tcp_chunk(ctrl, &mut tcp_stream, &mut t_buf) {
            InboundTcpChunk::Closed => break,
            InboundTcpChunk::WouldBlock => continue,
            InboundTcpChunk::Data(bytes) => {
                tcp_acc.extend_from_slice(&bytes);
                if tcp_acc.len() > MAX_RSP_ACCUM_BYTES {
                    tcp_acc.clear();
                    let err = build_rsp_frame(b"E05", false).unwrap_or_default();
                    let _ = tcp_stream.write_all(&err);
                    let _ = tcp_stream.flush();
                    return;
                }
                let mut detached = false;
                while let Some(dollar) = tcp_acc.iter().position(|&b| b == b'$') {
                    if dollar > 0 {
                        tcp_acc.drain(..dollar);
                    }
                    let Some(hash) = find_unescaped_rsp_hash(&tcp_acc) else {
                        break;
                    };
                    if tcp_acc.len() < hash + 3 {
                        break;
                    }
                    let payload = tcp_acc[1..hash].to_vec();
                    tcp_acc.drain(..hash + 3);
                    if payload.is_empty() {
                        continue;
                    }
                    let cmd = String::from_utf8_lossy(&payload);
                    if cmd.starts_with('G') {
                        ctrl.sync_registers(&cmd);
                    }
                    let regs_snapshot = ctrl.registers_snapshot();
                    let reply_bytes = compute_mock_rsp_response_with_policy_and_flash(
                        &cmd,
                        &regs_snapshot,
                        &mut nor_policy,
                        flash_bytes,
                    );
                    let reply_str = String::from_utf8_lossy(&reply_bytes).into_owned();
                    ctrl.record_telemetry("OUTBOUND", &reply_str);
                    if tcp_stream.write_all(&reply_bytes).is_err() {
                        return;
                    }
                    if cmd == "D" || cmd.starts_with("D;") || cmd == "k" || cmd.starts_with("vKill")
                    {
                        nor_policy = NorWritePolicy::NvramOnly;
                        detached = true;
                        break;
                    }
                }
                if !tcp_acc.contains(&b'$') {
                    tcp_acc.clear();
                }
                let _ = tcp_stream.flush();
                if detached {
                    return;
                }
            }
        }
    }
}

pub(super) fn handle_serial_session(
    ctrl: &GdbBridgeController,
    mut tcp_stream: TcpStream,
    serial_port: &mut Box<dyn serialport::SerialPort>,
) {
    prepare_gdb_tcp_stream(&mut tcp_stream);

    let mut s_buf = [0u8; 1024];
    let mut t_buf = [0u8; 1024];
    let mut tcp_acc: Vec<u8> = Vec::new();
    let mut nor_policy = NorWritePolicy::NvramOnly;
    let flash_bytes = ctrl.flash_bytes_snapshot();
    let mut last_inbound_was_g = false;
    let mut g_accum_buf = String::with_capacity(128);

    while is_session_open(ctrl) {
        match read_inbound_tcp_chunk(ctrl, &mut tcp_stream, &mut t_buf) {
            InboundTcpChunk::Closed => break,
            InboundTcpChunk::WouldBlock => {}
            InboundTcpChunk::Data(packet_bytes) => {
                let res = filter_host_rsp_tcp_stream_for_flash(
                    &mut tcp_acc,
                    &packet_bytes,
                    flash_bytes,
                    &mut nor_policy,
                );
                for raw_cmd in &res.observed_cmds {
                    let cmd = String::from_utf8_lossy(raw_cmd);
                    if cmd == "g" {
                        last_inbound_was_g = true;
                        g_accum_buf.clear();
                    } else if cmd.starts_with('G') {
                        ctrl.sync_registers(&cmd);
                    }
                }
                if !res.forward_to_serial.is_empty() {
                    let _ = serial_port.write_all(&res.forward_to_serial);
                    let _ = serial_port.flush();
                }
                if !res.blocked_host_replies.is_empty() {
                    let reply_str = String::from_utf8_lossy(&res.blocked_host_replies).into_owned();
                    ctrl.record_telemetry("OUTBOUND", &reply_str);
                    if tcp_stream.write_all(&res.blocked_host_replies).is_err() {
                        break;
                    }
                    let _ = tcp_stream.flush();
                }
                if res.detached {
                    for _ in 0..3 {
                        match serial_port.read(&mut s_buf) {
                            Ok(n) if n > 0 => {
                                let packet = String::from_utf8_lossy(&s_buf[..n]);
                                ctrl.record_telemetry("OUTBOUND", &packet);
                                let _ = tcp_stream.write_all(&s_buf[..n]);
                                let _ = tcp_stream.flush();
                            }
                            Ok(_) => thread::sleep(Duration::from_millis(20)),
                            Err(ref e) if crate::pico::is_transient_io_error(e) => {
                                thread::sleep(Duration::from_millis(20));
                            }
                            Err(_) => break,
                        }
                    }
                    break;
                }
            }
        }

        match serial_port.read(&mut s_buf) {
            Ok(0) => {}
            Ok(n) => {
                let packet = String::from_utf8_lossy(&s_buf[..n]);
                ctrl.record_telemetry("OUTBOUND", &packet);
                if last_inbound_was_g {
                    if g_accum_buf.len() + packet.len() > MAX_RSP_ACCUM_BYTES {
                        g_accum_buf.clear();
                        last_inbound_was_g = false;
                    } else {
                        g_accum_buf.push_str(&packet);
                        if g_accum_buf.contains('#') {
                            ctrl.sync_registers(&g_accum_buf);
                            last_inbound_was_g = false;
                            g_accum_buf.clear();
                        }
                    }
                }
                if tcp_stream.write_all(&s_buf[..n]).is_err() {
                    break;
                }
            }
            Err(ref e) if crate::pico::is_transient_io_error(e) => {}
            Err(_) => break,
        }
    }

    // A-15: Always issue Upper NOR lock frame when closing any serial GDB session (fail-closed)
    let lock_frame = build_nor_lock_frame();
    let _ = serial_port.write_all(&lock_frame);
    let _ = serial_port.flush();
}
