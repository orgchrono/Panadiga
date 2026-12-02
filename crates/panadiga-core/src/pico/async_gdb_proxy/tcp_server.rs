#![deny(unsafe_code)]

//! Synchronous TCP GDB/Ghidra RSP client loop bridged over Pico `BRIDGE 115200 PASSIVE`.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use serialport::SerialPort;

use crate::constants::AM34_FLASH_SIZE;

use super::super::rsp_codec::{NorWritePolicy, build_rsp_frame};
use super::{handle_panamon1_rsp_bytes_io_for_flash, query_panamon1_with_retry};

/// Serves one synchronous TCP GDB/Ghidra client (default 8 MiB NOR) by translating RSP packets
/// into `PANAMON1>` UART transactions on Pico `BRIDGE`.
pub fn serve_panamon1_tcp_client(
    tcp_stream: TcpStream,
    serial_port: &mut dyn SerialPort,
) -> std::io::Result<()> {
    serve_panamon1_tcp_client_for_flash(tcp_stream, serial_port, AM34_FLASH_SIZE as u64)
}

/// Serves one synchronous TCP GDB/Ghidra client for an explicit `flash_bytes` NOR capacity.
pub fn serve_panamon1_tcp_client_for_flash(
    mut tcp_stream: TcpStream,
    serial_port: &mut dyn SerialPort,
    flash_bytes: u64,
) -> std::io::Result<()> {
    let _ = tcp_stream.set_read_timeout(Some(Duration::from_millis(80)));
    let mut buf = [0u8; 2048];
    let mut rx_acc: Vec<u8> = Vec::new();
    let mut nor_policy = NorWritePolicy::NvramOnly;

    let result = (|| -> std::io::Result<()> {
        loop {
            match tcp_stream.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    rx_acc.extend_from_slice(&buf[..n]);
                    if rx_acc.len() > crate::pico::rsp_codec::MAX_RSP_ACCUM_BYTES {
                        rx_acc.clear();
                        if let Ok(err) = crate::pico::rsp_codec::build_rsp_frame(b"E05", false) {
                            let _ = tcp_stream.write_all(&err);
                            let _ = tcp_stream.flush();
                        }
                        return Ok(());
                    }
                    loop {
                        let first_dollar = rx_acc.iter().position(|&b| b == b'$');
                        let ctrl_c_limit = first_dollar.unwrap_or(rx_acc.len());
                        if let Some(ctrl_pos) =
                            rx_acc[..ctrl_c_limit].iter().position(|&b| b == 0x03)
                        {
                            rx_acc.remove(ctrl_pos);
                            let _ = tcp_stream
                                .write_all(&build_rsp_frame(b"S05", false).unwrap_or_default());
                            let _ = tcp_stream.flush();
                            continue;
                        }
                        let Some(dollar) = first_dollar else {
                            rx_acc.clear();
                            break;
                        };
                        let after_dollar = &rx_acc[dollar + 1..];
                        let Some(hash) =
                            crate::pico::rsp_codec::find_unescaped_rsp_hash(&rx_acc[dollar..])
                                .map(|h| h - 1)
                        else {
                            if dollar > 0 {
                                rx_acc.drain(..dollar);
                            }
                            break;
                        };
                        if after_dollar.len() < hash + 3 {
                            if dollar > 0 {
                                rx_acc.drain(..dollar);
                            }
                            break;
                        }
                        let cmd_bytes = after_dollar[..hash].to_vec();
                        rx_acc.drain(..dollar + 1 + hash + 3);
                        let _ = tcp_stream.write_all(b"+");
                        let reply = handle_panamon1_rsp_bytes_io_for_flash(
                            &cmd_bytes,
                            flash_bytes,
                            Some(serial_port),
                            &mut nor_policy,
                        );
                        tcp_stream.write_all(&reply)?;
                        tcp_stream.flush()?;
                        if cmd_bytes == b"k"
                            || cmd_bytes == b"D"
                            || cmd_bytes.starts_with(b"D;")
                            || cmd_bytes.starts_with(b"vKill")
                        {
                            return Ok(());
                        }
                    }
                }
                Err(ref e)
                    if e.kind() == std::io::ErrorKind::TimedOut
                        || e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    })();

    if nor_policy == NorWritePolicy::UpperNorAppUnlocked {
        let _ = query_panamon1_with_retry(serial_port, "U LOCK", Duration::from_millis(1000));
    }
    result
}
