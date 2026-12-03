//! GDB RSP packet and incremental TCP stream filtering against Spansion NOR & MMIO invariants.

use crate::constants::AM34_FLASH_SIZE;

use super::encode::{encode_rsp_frame_raw, rsp_checksum};
use super::policy::{
    MAX_RSP_ACCUM_BYTES, NorWritePolicy, is_am34_lethal_mmio_address,
    is_nor_write_blocked_for_flash, span_wraps_u32,
};

fn encode_policy_rsp_reply(payload: &[u8]) -> Vec<u8> {
    encode_rsp_frame_raw(payload)
}

fn parse_hex_addr_len_pair(hdr: &str) -> Option<(u32, usize)> {
    let (addr_s, len_s) = hdr.split_once(',')?;
    let addr = u32::from_str_radix(addr_s.trim(), 16).ok()?;
    let len = usize::from_str_radix(len_s.trim(), 16).ok()?;
    let effective = len.max(1);
    if span_wraps_u32(addr, effective) {
        return None;
    }
    Some((addr, effective))
}

/// Validates an inbound host GDB RSP command payload for `flash_bytes` NOR capacity before forwarding to target serial/Pico.
/// Returns `Some(rsp_error_frame)` when blocked (`E05`/`E01`), or `None` when permitted.
pub fn filter_host_rsp_packet_for_flash(
    cmd_payload: &[u8],
    flash_bytes: u64,
    nor_policy: &mut NorWritePolicy,
) -> Option<Vec<u8>> {
    if cmd_payload == b"qPanadigaNorUnlock:CONFIRM_UPPER_NOR" {
        *nor_policy = NorWritePolicy::UpperNorAppUnlocked;
        return None;
    }
    if cmd_payload.starts_with(b"qPanadigaNorUnlock") {
        return Some(encode_policy_rsp_reply(b"E01"));
    }
    if cmd_payload == b"qPanadigaNorLock" {
        *nor_policy = NorWritePolicy::NvramOnly;
        return None;
    }
    if cmd_payload == b"qRcmd" || cmd_payload.starts_with(b"qRcmd,") {
        return Some(encode_policy_rsp_reply(b"E05"));
    }

    if let Some(after) = cmd_payload.strip_prefix(b"vFlashErase:") {
        let Ok(spec) = std::str::from_utf8(after) else {
            return Some(encode_policy_rsp_reply(b"E05"));
        };
        let Some((addr, len)) = parse_hex_addr_len_pair(spec) else {
            return Some(encode_policy_rsp_reply(b"E05"));
        };
        if is_nor_write_blocked_for_flash(addr, len, flash_bytes, *nor_policy) {
            return Some(encode_policy_rsp_reply(b"E05"));
        }
        return None;
    }

    if let Some(after) = cmd_payload.strip_prefix(b"vFlashWrite:") {
        let addr_part = after.split(|&b| b == b':').next().unwrap_or(after);
        let data_len = after
            .iter()
            .position(|&b| b == b':')
            .map(|p| after.len().saturating_sub(p + 1))
            .unwrap_or(1)
            .max(1);
        let Ok(addr_str) = std::str::from_utf8(addr_part) else {
            return Some(encode_policy_rsp_reply(b"E05"));
        };
        let Ok(addr) = u32::from_str_radix(addr_str.trim(), 16) else {
            return Some(encode_policy_rsp_reply(b"E05"));
        };
        if is_nor_write_blocked_for_flash(addr, data_len, flash_bytes, *nor_policy) {
            return Some(encode_policy_rsp_reply(b"E05"));
        }
        return None;
    }

    let first = cmd_payload.first().copied();
    if matches!(first, Some(b'm' | b'x' | b'M' | b'X')) {
        let header_bytes = cmd_payload
            .split(|&b| b == b':')
            .next()
            .unwrap_or(cmd_payload);
        let Ok(hdr) = std::str::from_utf8(header_bytes) else {
            return Some(encode_policy_rsp_reply(b"E05"));
        };
        let Some((addr, len)) = parse_hex_addr_len_pair(&hdr[1..]) else {
            return Some(encode_policy_rsp_reply(b"E05"));
        };
        if matches!(first, Some(b'm' | b'x')) {
            if is_am34_lethal_mmio_address(addr, len) {
                return Some(encode_policy_rsp_reply(b"E05"));
            }
        } else if is_nor_write_blocked_for_flash(addr, len, flash_bytes, *nor_policy) {
            return Some(encode_policy_rsp_reply(b"E05"));
        }
    }
    None
}

/// Validates an inbound host GDB RSP command payload (default 8 MiB NOR) before forwarding to target serial/Pico.
pub fn filter_host_rsp_packet(
    cmd_payload: &[u8],
    nor_policy: &mut NorWritePolicy,
) -> Option<Vec<u8>> {
    filter_host_rsp_packet_for_flash(cmd_payload, AM34_FLASH_SIZE as u64, nor_policy)
}

/// Output produced by [`filter_host_rsp_tcp_stream`] for an inbound TCP RSP chunk.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct HostRspStreamFilterResult {
    pub forward_to_serial: Vec<u8>,
    pub blocked_host_replies: Vec<u8>,
    pub observed_cmds: Vec<Vec<u8>>,
    pub detached: bool,
}

fn push_allowed_oob_rsp_bytes(dst: &mut Vec<u8>, raw: &[u8]) {
    for &b in raw {
        if matches!(b, b'+' | b'-' | 0x03) {
            dst.push(b);
        }
    }
}

/// Returns the byte index of the first unescaped `'#'` in an RSP buffer starting at `'$'`.
#[must_use]
pub fn find_unescaped_rsp_hash(buf: &[u8]) -> Option<usize> {
    let mut escaped = false;
    for (i, &b) in buf.iter().enumerate().skip(1) {
        if escaped {
            escaped = false;
            continue;
        }
        if b == 0x7D {
            escaped = true;
            continue;
        }
        if b == b'#' {
            return Some(i);
        }
    }
    None
}

/// Validates a 2-hex-digit RSP frame checksum (`#hh`) strictly against `payload` (rejects non-hex).
#[must_use]
pub fn verify_rsp_frame_checksum(payload: &[u8], hex_csum: &[u8]) -> bool {
    if hex_csum.len() != 2 {
        return false;
    }
    let Ok(hex_str) = std::str::from_utf8(hex_csum) else {
        return false;
    };
    let Ok(parsed) = u8::from_str_radix(hex_str, 16) else {
        return false;
    };
    parsed == rsp_checksum(payload)
}

/// Incrementally frames TCP RSP input in `acc` for `flash_bytes` NOR capacity, dropping blocked packets before serial TX.
pub fn filter_host_rsp_tcp_stream_for_flash(
    acc: &mut Vec<u8>,
    incoming: &[u8],
    flash_bytes: u64,
    nor_policy: &mut NorWritePolicy,
) -> HostRspStreamFilterResult {
    acc.extend_from_slice(incoming);
    let mut out = HostRspStreamFilterResult::default();
    if acc.len() > MAX_RSP_ACCUM_BYTES {
        acc.clear();
        out.blocked_host_replies
            .extend_from_slice(&encode_policy_rsp_reply(b"E05"));
        return out;
    }

    loop {
        let Some(dollar) = acc.iter().position(|&b| b == b'$') else {
            push_allowed_oob_rsp_bytes(&mut out.forward_to_serial, acc);
            acc.clear();
            break;
        };
        if dollar > 0 {
            push_allowed_oob_rsp_bytes(&mut out.forward_to_serial, &acc[..dollar]);
            acc.drain(..dollar);
        }
        let Some(hash) = find_unescaped_rsp_hash(acc) else {
            break;
        };
        if acc.len() < hash + 3 {
            break;
        }
        let payload = acc[1..hash].to_vec();
        let checksum_ok = verify_rsp_frame_checksum(&payload, &acc[hash + 1..hash + 3]);
        out.observed_cmds.push(payload.clone());
        if payload.starts_with(b"qPanadigaNorUnlock") && !checksum_ok {
            out.blocked_host_replies
                .extend_from_slice(&encode_policy_rsp_reply(b"E01"));
            acc.drain(..hash + 3);
            continue;
        }
        if !checksum_ok {
            out.blocked_host_replies.push(b'-');
            acc.drain(..hash + 3);
            continue;
        }
        match filter_host_rsp_packet_for_flash(&payload, flash_bytes, nor_policy) {
            None => {
                out.forward_to_serial.extend_from_slice(&acc[..hash + 3]);
                if payload == b"D" || payload.starts_with(b"D;") {
                    *nor_policy = NorWritePolicy::NvramOnly;
                    out.detached = true;
                    acc.clear();
                    break;
                }
                if payload == b"k" || payload.starts_with(b"vKill") || payload.starts_with(b"R") {
                    *nor_policy = NorWritePolicy::NvramOnly;
                }
            }
            Some(err_reply) => {
                out.blocked_host_replies.push(b'+');
                out.blocked_host_replies.extend_from_slice(&err_reply);
            }
        }
        acc.drain(..hash + 3);
    }

    out
}

/// Incrementally frames TCP RSP input in `acc` (default 8 MiB NOR), dropping blocked packets before serial TX.
pub fn filter_host_rsp_tcp_stream(
    acc: &mut Vec<u8>,
    incoming: &[u8],
    nor_policy: &mut NorWritePolicy,
) -> HostRspStreamFilterResult {
    filter_host_rsp_tcp_stream_for_flash(acc, incoming, AM34_FLASH_SIZE as u64, nor_policy)
}
