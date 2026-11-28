//! Layered Spansion NOR Flash write-protection policies (`NvramOnly` vs `UpperNorAppUnlocked`).

use serde::{Deserialize, Serialize};

use crate::constants::{
    AM34_FLASH_BASE, AM34_FLASH_CRITICAL_IPL_SIZE, AM34_FLASH_IPL_SIZE, AM34_FLASH_SIZE,
    AM34_FLASH_UNCACHED_BASE, AM34_NVRAM_BASE, AM34_NVRAM_UNCACHED_BASE, AM34_SDRAM_BASE,
    AM34_SDRAM_SIZE, AM34_SRAM_BASE, AM34_SRAM_SIZE, FLASH_16MB_NVRAM_SIZE_BYTES,
    SPANSION_MICROSECTOR_SIZE, SPANSION_NVRAM_SIZE_BYTES,
};

use super::encode::encode_rsp_frame_raw;

pub use crate::constants::AM34_LETHAL_MMIO_ADDR;

/// Strictly read-only IPL NOR windows (`0x80000000..0x807EFFFF` cached & `0x84000000..0x847EFFFF` uncached).
pub const IPL_READONLY_RANGES: [(u64, u64); 2] = [
    (AM34_FLASH_BASE as u64, AM34_NVRAM_BASE as u64),
    (
        AM34_FLASH_UNCACHED_BASE as u64,
        AM34_NVRAM_UNCACHED_BASE as u64,
    ),
];

/// Permanently read-only Critical Boot IPL windows (`SA0..SA10` = 256 KiB: `0x80000000..0x8003FFFF` & `0x84000000..0x8403FFFF`).
pub const CRITICAL_IPL_BOOT_RANGES: [(u64, u64); 2] = [
    (
        AM34_FLASH_BASE as u64,
        AM34_FLASH_BASE as u64 + AM34_FLASH_CRITICAL_IPL_SIZE as u64,
    ),
    (
        AM34_FLASH_UNCACHED_BASE as u64,
        AM34_FLASH_UNCACHED_BASE as u64 + AM34_FLASH_CRITICAL_IPL_SIZE as u64,
    ),
];

/// Layered GDB RSP NOR flash write protection policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum NorWritePolicy {
    /// Default `U99`-safe mode: blocks all IPL/App NOR (`0x80000000..nvram_start-1`), permitting NVRAM & RAM/MMIO only.
    #[default]
    NvramOnly,
    /// Advanced engineering mode: unlocks Upper NOR App/BGO (`0x80040000..nvram_start-1`), permanently blocking `SA0..SA10`.
    UpperNorAppUnlocked,
}

fn address_overlaps_ranges(addr: u32, length: usize, ranges: &[(u64, u64)]) -> bool {
    let start = addr as u64;
    let span = length.max(1) as u64;
    let end = start.saturating_add(span).min(0x1_0000_0000);
    ranges.iter().any(|&(lo, hi)| start < hi && end > lo)
}

fn normalize_flash_bytes(flash_bytes: u64) -> u64 {
    match flash_bytes {
        0x0020_0000 | 0x0040_0000 | 0x0080_0000 | 0x0100_0000 => flash_bytes,
        _ => AM34_FLASH_SIZE as u64,
    }
}

fn nor_nvram_offset_for_flash(flash_bytes: u64) -> u64 {
    let total = normalize_flash_bytes(flash_bytes);
    let nvram_size = if total >= 16 * 1024 * 1024 {
        FLASH_16MB_NVRAM_SIZE_BYTES as u64
    } else {
        SPANSION_NVRAM_SIZE_BYTES as u64
    };
    total.saturating_sub(nvram_size)
}

/// Returns `true` when `[addr, addr + length)` touches cached or uncached NOR flash for a target `flash_bytes` capacity.
pub fn is_flash_address_in_range(addr: u32, length: usize, flash_bytes: u64) -> bool {
    let span = normalize_flash_bytes(flash_bytes);
    let cached_lo = AM34_FLASH_BASE as u64;
    let uncached_lo = AM34_FLASH_UNCACHED_BASE as u64;
    let ranges = [
        (cached_lo, cached_lo + span),
        (uncached_lo, uncached_lo + span),
    ];
    address_overlaps_ranges(addr, length, &ranges)
}

/// Returns `true` when `[addr, addr + length)` touches NVRAM micro-sectors for a target `flash_bytes` capacity.
pub fn is_nvram_address_for_flash(addr: u32, length: usize, flash_bytes: u64) -> bool {
    let total = normalize_flash_bytes(flash_bytes);
    let nvram_off = nor_nvram_offset_for_flash(total);
    let cached_lo = AM34_FLASH_BASE as u64;
    let uncached_lo = AM34_FLASH_UNCACHED_BASE as u64;
    let ranges = [
        (cached_lo + nvram_off, cached_lo + total),
        (uncached_lo + nvram_off, uncached_lo + total),
    ];
    address_overlaps_ranges(addr, length, &ranges)
}

/// Returns `true` when `[addr, addr + length)` touches read-only Spansion IPL/Upper NOR for `flash_bytes` under `NvramOnly`.
pub fn is_ipl_readonly_address_for_flash(addr: u32, length: usize, flash_bytes: u64) -> bool {
    let nvram_off = nor_nvram_offset_for_flash(flash_bytes);
    let cached_lo = AM34_FLASH_BASE as u64;
    let uncached_lo = AM34_FLASH_UNCACHED_BASE as u64;
    let ranges = [
        (cached_lo, cached_lo + nvram_off),
        (uncached_lo, uncached_lo + nvram_off),
    ];
    address_overlaps_ranges(addr, length, &ranges)
}

/// Permanently blocked AM34 lethal MMIO register (`0xC000100C..0xC000100F`, WDT/bus hang on read or write).
pub const AM34_LETHAL_MMIO_LEN: usize = 4;

/// Full AM34 CS0 NOR bus aperture (`0x80000000..0x88000000`, cached + uncached + address-alias mirrors).
pub const AM34_CS0_APERTURE_START: u64 = AM34_FLASH_BASE as u64;
pub const AM34_CS0_APERTURE_END: u64 = AM34_FLASH_UNCACHED_BASE as u64 + 0x0400_0000;

/// Returns `true` when `[addr, addr + length)` wraps past the 32-bit AM34 address space.
#[must_use]
pub fn span_wraps_u32(addr: u32, length: usize) -> bool {
    length > 0 && u64::from(addr).saturating_add(length as u64) > 0x1_0000_0000
}

/// Returns `true` when `[addr, addr + length)` touches any lethal AM34 MMIO trap (`0xC000100C..0xC000100F` or `0xDC0F0000..0xDC0F000F`) or wraps 32-bit VA space.
pub fn is_am34_lethal_mmio_address(addr: u32, length: usize) -> bool {
    if span_wraps_u32(addr, length) {
        return true;
    }
    let lo1 = AM34_LETHAL_MMIO_ADDR as u64;
    let hi1 = lo1 + AM34_LETHAL_MMIO_LEN as u64;
    let lo2 = crate::ssot::pico_header::P7501_AM34_LETHAL_REG2_ADDR_SSOT as u64;
    let hi2 = lo2 + crate::ssot::pico_header::P7501_AM34_LETHAL_REG2_LEN_SSOT as u64;
    address_overlaps_ranges(addr, length, &[(lo1, hi1), (lo2, hi2)])
}

fn is_cs0_alias_mirror_for_flash(addr: u32, length: usize, flash_bytes: u64) -> bool {
    let start = addr as u64;
    let span = length.max(1) as u64;
    let end = start.saturating_add(span).min(0x1_0000_0000);
    if !(start < AM34_CS0_APERTURE_END && end > AM34_CS0_APERTURE_START) {
        return false;
    }
    let total = normalize_flash_bytes(flash_bytes);
    let cached_lo = AM34_FLASH_BASE as u64;
    let uncached_lo = AM34_FLASH_UNCACHED_BASE as u64;
    let in_cached_primary = start >= cached_lo && end <= cached_lo + total;
    let in_uncached_primary = start >= uncached_lo && end <= uncached_lo + total;
    !(in_cached_primary || in_uncached_primary)
}

/// Evaluates whether a GDB RSP memory write is blocked (`E05`) for arbitrary DIGA flash capacities (`2`/`4`/`8`/`16` MiB).
pub fn is_nor_write_blocked_for_flash(
    addr: u32,
    length: usize,
    flash_bytes: u64,
    policy: NorWritePolicy,
) -> bool {
    if is_am34_lethal_mmio_address(addr, length) {
        return true;
    }
    if is_cs0_alias_mirror_for_flash(addr, length, flash_bytes) {
        return true;
    }
    match policy {
        NorWritePolicy::NvramOnly => is_ipl_readonly_address_for_flash(addr, length, flash_bytes),
        NorWritePolicy::UpperNorAppUnlocked => is_critical_ipl_boot_address(addr, length),
    }
}

/// Returns `true` when `[addr, addr + length)` touches read-only Spansion IPL NOR flash (`NvramOnly` policy).
pub fn is_ipl_readonly_address(addr: u32, length: usize) -> bool {
    address_overlaps_ranges(addr, length, &IPL_READONLY_RANGES)
}

/// Returns `true` when `[addr, addr + length)` touches Critical Boot IPL (`SA0..SA10`: first 256 KiB).
pub fn is_critical_ipl_boot_address(addr: u32, length: usize) -> bool {
    address_overlaps_ranges(addr, length, &CRITICAL_IPL_BOOT_RANGES)
}

/// Evaluates whether a GDB RSP memory write is blocked (`E05`) under the given [`NorWritePolicy`].
pub fn is_nor_write_blocked_with_policy(addr: u32, length: usize, policy: NorWritePolicy) -> bool {
    is_nor_write_blocked_for_flash(addr, length, AM34_FLASH_SIZE as u64, policy)
}

/// Renders the canonical AM34 GDB `qXfer:memory-map:read` XML descriptor from SSOT constants.
#[must_use]
pub fn build_am34_gdb_memory_map_xml(include_sdram: bool, ipl_as_flash_sectors: bool) -> String {
    let mut xml = format!(
        "<memory-map><memory type=\"ram\" start=\"0x{AM34_SRAM_BASE:08X}\" length=\"0x{AM34_SRAM_SIZE:08X}\"/>"
    );
    if include_sdram {
        xml.push_str(&format!(
            "<memory type=\"ram\" start=\"0x{AM34_SDRAM_BASE:08X}\" length=\"0x{AM34_SDRAM_SIZE:08X}\"/>"
        ));
    }
    if ipl_as_flash_sectors {
        let sector_64k = SPANSION_MICROSECTOR_SIZE * 8;
        xml.push_str(&format!(
            "<memory type=\"flash\" start=\"0x{AM34_FLASH_BASE:08X}\" length=\"0x{AM34_FLASH_IPL_SIZE:08X}\"><property name=\"blocksize\">0x{sector_64k:X}</property></memory>"
        ));
    } else {
        xml.push_str(&format!(
            "<memory type=\"rom\" start=\"0x{AM34_FLASH_BASE:08X}\" length=\"0x{AM34_FLASH_IPL_SIZE:08X}\"/>"
        ));
    }
    xml.push_str(&format!(
        "<memory type=\"flash\" start=\"0x{AM34_NVRAM_BASE:08X}\" length=\"0x{SPANSION_NVRAM_SIZE_BYTES:08X}\"><property name=\"blocksize\">0x{SPANSION_MICROSECTOR_SIZE:X}</property></memory></memory-map>"
    ));
    xml
}

/// Validates and parses a GDB RSP listen socket strictly requiring a loopback IP (`127.0.0.1` / `[::1]`).
pub fn parse_loopback_socket_addr(listen_addr: &str) -> anyhow::Result<std::net::SocketAddr> {
    let trimmed = listen_addr.trim();
    let sock_addr: std::net::SocketAddr = trimmed.parse().map_err(|e| {
        anyhow::anyhow!("Invalid GDB listen socket '{trimmed}' (expected loopback IP:port): {e}")
    })?;
    if !sock_addr.ip().is_loopback() {
        anyhow::bail!(
            "GDB RSP listener MUST bind strictly to loopback (127.0.0.1 or [::1]), got '{trimmed}'"
        );
    }
    Ok(sock_addr)
}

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

/// Validates an inbound host GDB RSP command payload before forwarding to target serial/Pico.
/// Returns `Some(rsp_error_frame)` when blocked (`E05`/`E01`), or `None` when permitted.
pub fn filter_host_rsp_packet(
    cmd_payload: &[u8],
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

    if let Some(after) = cmd_payload.strip_prefix(b"vFlashErase:") {
        let Ok(spec) = std::str::from_utf8(after) else {
            return Some(encode_policy_rsp_reply(b"E05"));
        };
        let Some((addr, len)) = parse_hex_addr_len_pair(spec) else {
            return Some(encode_policy_rsp_reply(b"E05"));
        };
        if is_nor_write_blocked_for_flash(addr, len, AM34_FLASH_SIZE as u64, *nor_policy) {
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
        if is_nor_write_blocked_for_flash(addr, data_len, AM34_FLASH_SIZE as u64, *nor_policy) {
            return Some(encode_policy_rsp_reply(b"E05"));
        }
        return None;
    }

    let first = cmd_payload.first().copied();
    if matches!(first, Some(b'm' | b'M' | b'X')) {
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
        if first == Some(b'm') {
            if is_am34_lethal_mmio_address(addr, len) {
                return Some(encode_policy_rsp_reply(b"E05"));
            }
        } else if is_nor_write_blocked_for_flash(addr, len, AM34_FLASH_SIZE as u64, *nor_policy) {
            return Some(encode_policy_rsp_reply(b"E05"));
        }
    }
    None
}

/// Output produced by [`filter_host_rsp_tcp_stream`] for an inbound TCP RSP chunk.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct HostRspStreamFilterResult {
    pub forward_to_serial: Vec<u8>,
    pub blocked_host_replies: Vec<u8>,
    pub observed_cmds: Vec<Vec<u8>>,
}

/// Incrementally frames TCP RSP input in `acc`, dropping blocked packets before serial TX.
pub fn filter_host_rsp_tcp_stream(
    acc: &mut Vec<u8>,
    incoming: &[u8],
    nor_policy: &mut NorWritePolicy,
) -> HostRspStreamFilterResult {
    acc.extend_from_slice(incoming);
    let mut out = HostRspStreamFilterResult::default();

    loop {
        let Some(dollar) = acc.iter().position(|&b| b == b'$') else {
            out.forward_to_serial.extend_from_slice(acc);
            acc.clear();
            break;
        };
        if dollar > 0 {
            out.forward_to_serial.extend_from_slice(&acc[..dollar]);
            acc.drain(..dollar);
        }
        let Some(hash) = acc[1..].iter().position(|&b| b == b'#').map(|i| i + 1) else {
            break;
        };
        if acc.len() < hash + 3 {
            break;
        }
        let payload = acc[1..hash].to_vec();
        out.observed_cmds.push(payload.clone());
        match filter_host_rsp_packet(&payload, nor_policy) {
            None => out.forward_to_serial.extend_from_slice(&acc[..hash + 3]),
            Some(err_reply) => {
                out.blocked_host_replies.push(b'+');
                out.blocked_host_replies.extend_from_slice(&err_reply);
            }
        }
        acc.drain(..hash + 3);
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_lethal_mmio_and_cs0_alias_mirrors_across_capacities() {
        assert!(is_am34_lethal_mmio_address(0xC000_100C, 4));
        assert!(is_am34_lethal_mmio_address(0xC000_100A, 4));
        assert!(is_nor_write_blocked_with_policy(
            0xC000_100C,
            4,
            NorWritePolicy::UpperNorAppUnlocked
        ));
        // CS0 alias mirrors on 8 MiB flash must be blocked even when Upper NOR is unlocked
        assert!(is_nor_write_blocked_with_policy(
            0x8080_0000,
            4,
            NorWritePolicy::UpperNorAppUnlocked
        ));
        assert!(is_nor_write_blocked_with_policy(
            0x8480_0000,
            4,
            NorWritePolicy::UpperNorAppUnlocked
        ));
        // Straddle past top of 8 MiB NVRAM must be blocked
        assert!(is_nor_write_blocked_with_policy(
            0x807F_FFFC,
            8,
            NorWritePolicy::NvramOnly
        ));
        // 4 MiB flash CS0 mirror at 0x80400000 must be blocked
        assert!(is_nor_write_blocked_for_flash(
            0x8040_0000,
            4,
            4 * 1024 * 1024,
            NorWritePolicy::UpperNorAppUnlocked
        ));
    }

    #[test]
    fn nor_policy_guards_32bit_wrap_and_16mb_upper_nor() {
        assert!(is_ipl_readonly_address(0x8400_0000, 1));
        assert!(is_critical_ipl_boot_address(0x8400_0000, 1));
        assert!(!address_overlaps_ranges(
            0xFFFF_FFFF,
            16,
            &[(0x8000_0000, 0x8004_0000)]
        ));
        assert!(is_nor_write_blocked_for_flash(
            0x8080_0000,
            4,
            16 * 1024 * 1024,
            NorWritePolicy::NvramOnly
        ));
        assert!(!is_nor_write_blocked_for_flash(
            0x80FE_0000,
            4,
            16 * 1024 * 1024,
            NorWritePolicy::NvramOnly
        ));
        // F2: 2 MiB (0x801F0000) & 4 MiB (0x803F0000) NVRAM must NOT be clamped up to 8 MiB IPL.
        assert!(is_nvram_address_for_flash(0x801F_0000, 4, 2 * 1024 * 1024));
        assert!(!is_flash_address_in_range(0x8040_0000, 4, 2 * 1024 * 1024));
        assert!(!is_nor_write_blocked_for_flash(
            0x801F_0000,
            4,
            2 * 1024 * 1024,
            NorWritePolicy::NvramOnly
        ));
        assert!(is_nor_write_blocked_for_flash(
            0x801E_FFFF,
            1,
            2 * 1024 * 1024,
            NorWritePolicy::NvramOnly
        ));
        assert!(is_nvram_address_for_flash(0x843F_0000, 4, 4 * 1024 * 1024));
        assert!(!is_nor_write_blocked_for_flash(
            0x843F_0000,
            4,
            4 * 1024 * 1024,
            NorWritePolicy::NvramOnly
        ));
        assert!(is_nor_write_blocked_for_flash(
            0x803E_FFFF,
            1,
            4 * 1024 * 1024,
            NorWritePolicy::NvramOnly
        ));
        assert!(span_wraps_u32(0xFFFF_FFF8, 16));
        assert!(!span_wraps_u32(0xFFFF_FFF0, 16));
        assert!(is_am34_lethal_mmio_address(0xDC0F_0000, 4));
        assert!(!is_am34_lethal_mmio_address(0xDC0F_0080, 4));
        assert!(is_nor_write_blocked_with_policy(
            0xFFFF_FFF8,
            16,
            NorWritePolicy::UpperNorAppUnlocked
        ));
    }
}
