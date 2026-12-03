//! Layered Spansion NOR Flash write-protection policies (`NvramOnly` vs `UpperNorAppUnlocked`).

use serde::{Deserialize, Serialize};

use crate::constants::{
    AM34_FLASH_BASE, AM34_FLASH_CRITICAL_IPL_SIZE, AM34_FLASH_SIZE, AM34_FLASH_UNCACHED_BASE,
    AM34_NVRAM_BASE, AM34_NVRAM_UNCACHED_BASE, AM34_SDRAM_BASE, AM34_SDRAM_SIZE, AM34_SRAM_BASE,
    AM34_SRAM_SIZE, FLASH_16MB_NVRAM_SIZE_BYTES, SPANSION_MICROSECTOR_SIZE,
    SPANSION_NVRAM_SIZE_BYTES,
};

pub use super::stream_filter::{
    HostRspStreamFilterResult, filter_host_rsp_packet, filter_host_rsp_packet_for_flash,
    filter_host_rsp_tcp_stream, filter_host_rsp_tcp_stream_for_flash, find_unescaped_rsp_hash,
    verify_rsp_frame_checksum,
};

/// Hard ceiling (`64 KiB`) on inbound GDB RSP stream accumulation buffers across bridges/proxies.
pub const MAX_RSP_ACCUM_BYTES: usize = 65536;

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

pub(super) fn address_overlaps_ranges(addr: u32, length: usize, ranges: &[(u64, u64)]) -> bool {
    let start = addr as u64;
    let span = length.max(1) as u64;
    let end = start.saturating_add(span).min(0x1_0000_0000);
    ranges.iter().any(|&(lo, hi)| start < hi && end > lo)
}

/// Normalizes raw flash byte capacity to a supported Spansion NOR tier (`2 MiB`, `4 MiB`, `8 MiB`, or `16 MiB`).
#[must_use]
pub fn normalize_flash_bytes(flash_bytes: u64) -> u64 {
    match flash_bytes {
        0x0020_0000 | 0x0040_0000 | 0x0080_0000 | 0x0100_0000 => flash_bytes,
        _ => AM34_FLASH_SIZE as u64,
    }
}

/// Computes the byte offset where NVRAM micro-sectors start for a target NOR `flash_bytes` capacity.
#[must_use]
pub fn nor_nvram_offset_for_flash(flash_bytes: u64) -> u64 {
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

pub fn is_cs0_alias_mirror_for_flash(addr: u32, length: usize, flash_bytes: u64) -> bool {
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

/// Renders the canonical AM34 GDB `qXfer:memory-map:read` XML descriptor for `flash_bytes` NOR capacity.
#[must_use]
pub fn build_am34_gdb_memory_map_xml_for_flash(
    flash_bytes: u64,
    include_sdram: bool,
    ipl_as_flash_sectors: bool,
) -> String {
    let total = normalize_flash_bytes(flash_bytes);
    let nvram_offset = nor_nvram_offset_for_flash(total);
    let ipl_len = nvram_offset as u32;
    let nvram_base = AM34_FLASH_BASE + ipl_len;
    let nvram_len = (total - nvram_offset) as u32;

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
            "<memory type=\"flash\" start=\"0x{AM34_FLASH_BASE:08X}\" length=\"0x{ipl_len:08X}\"><property name=\"blocksize\">0x{sector_64k:X}</property></memory>"
        ));
    } else {
        xml.push_str(&format!(
            "<memory type=\"rom\" start=\"0x{AM34_FLASH_BASE:08X}\" length=\"0x{ipl_len:08X}\"/>"
        ));
    }
    xml.push_str(&format!(
        "<memory type=\"flash\" start=\"0x{nvram_base:08X}\" length=\"0x{nvram_len:08X}\"><property name=\"blocksize\">0x{SPANSION_MICROSECTOR_SIZE:X}</property></memory></memory-map>"
    ));
    xml
}

/// Renders the canonical AM34 8 MiB GDB `qXfer:memory-map:read` XML descriptor from SSOT constants.
#[must_use]
pub fn build_am34_gdb_memory_map_xml(include_sdram: bool, ipl_as_flash_sectors: bool) -> String {
    build_am34_gdb_memory_map_xml_for_flash(
        AM34_FLASH_SIZE as u64,
        include_sdram,
        ipl_as_flash_sectors,
    )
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
