#![deny(unsafe_code)]

//! Self-extracting MN103S `Nor-FROM` SDRAM capsule packer/unpacker for `SA11..=SA12`.

use std::io::{Read, Write};

use anyhow::{Result, bail};
use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;

use crate::re::bgo_unbrick::PROG061_EXPECTED_SIZE;
use crate::re::mn10300_emit::{emit_add_sp_imm8, emit_call32_abs, emit_cmp_imm, emit_mov_imm32};
use crate::re::sata_bridge_fix::{
    SATA_BRIDGE_STATE_WAIT_1000MS, inspect_prog061_sata_bridge_reset_site,
};
use crate::re::sata_hdd_autoboot::{
    PROG061_HDD_AUTOBOOT_STATE_ENABLED, inspect_prog061_hdd_autoboot_site,
};

pub(super) const SA11_12_OFFSET: usize = 0x4_0000;
pub(super) const SA11_12_END: usize = 0x6_0000;
pub(super) const SELF_UNPACK_HEADER_BYTES: usize = 0x100;
const TRAMPOLINE_OFFSET: usize = 0xA0;
const TRAMPOLINE_MAX_BYTES: usize = 0x5C;

/// Exact byte length of the SDRAM self-unpacker prefix preceding the zlib stream (`0x100` / `256 B`).
pub const NOR_AUTOBOOT_CAPSULE_HEADER_BYTES: usize = SELF_UNPACK_HEADER_BYTES;
/// Byte offset within the 256 B NOR autoboot self-unpacker header carrying [`NOR_AUTOBOOT_CAPSULE_MAGIC_LE`].
pub const NOR_AUTOBOOT_CAPSULE_MAGIC_OFFSET: usize = 0xFC;
/// Canonical 4-byte little-endian signature (`"NAUT"`, `0x5455_414E`) stamped at [`NOR_AUTOBOOT_CAPSULE_MAGIC_OFFSET`] (`+0xFC`).
pub const NOR_AUTOBOOT_CAPSULE_MAGIC_LE: u32 = u32::from_le_bytes(*b"NAUT");

const VA_FVU_ENTRY: u32 = 0x5040_0000;
const VA_FVU_UNCACHED_DST: u32 = 0x9040_0000;
const VA_AUTOBOOT_UNPACK_DST: u32 = 0x9100_0000;
const VA_AUTOBOOT_TRAMP_DST: u32 = 0x9104_0000;
const VA_RAM_TRAMP_SRC: u32 = 0x9040_00A0;
const VA_RAM_ZLIB_SRC: u32 = 0x9040_0100;
const VA_LOADER_UNCOMPRESS: u32 = 0x4402_834D;
const VA_LOADER_MEMCPY: u32 = 0x4402_A34A;
const VA_LOADER_MEDIA_GATE: u32 = 0x4400_8BC5;
const VA_AM34_CHCTR: u32 = 0xC000_0070;

fn assemble_sa11_12_self_unpacker(zlen: usize) -> Result<[u8; SELF_UNPACK_HEADER_BYTES]> {
    let zlen32 = u32::try_from(zlen)?;
    let mut hdr = [0xFFu8; SELF_UNPACK_HEADER_BYTES];

    let mut p1 = Vec::with_capacity(TRAMPOLINE_OFFSET);
    emit_add_sp_imm8(&mut p1, -0x20);
    let _ = emit_mov_imm32(&mut p1, 0xCC, PROG061_EXPECTED_SIZE as u32);
    p1.extend_from_slice(&[0x42, 0x18]);
    let _ = emit_mov_imm32(&mut p1, 0xCC, VA_RAM_ZLIB_SRC);
    p1.extend_from_slice(&[0x42, 0x0C]);
    let _ = emit_mov_imm32(&mut p1, 0xCC, zlen32);
    p1.extend_from_slice(&[0x42, 0x10]);
    p1.extend_from_slice(&[0x3C, 0x20, 0x18, 0xF1, 0xD1]);
    let _ = emit_mov_imm32(&mut p1, 0xCC, VA_AUTOBOOT_UNPACK_DST);
    emit_call32_abs(&mut p1, VA_FVU_ENTRY, VA_LOADER_UNCOMPRESS);
    emit_cmp_imm(&mut p1, 0, 0);
    let bne1 = p1.len();
    p1.extend_from_slice(&[0xC9, 0x00]);
    p1.extend_from_slice(&[0x58, 0x18]);
    let _ = emit_mov_imm32(&mut p1, 0xC8, PROG061_EXPECTED_SIZE as u32);
    let bne2 = p1.len();
    p1.extend_from_slice(&[0xC9, 0x00]);
    p1.extend_from_slice(&[0x80, TRAMPOLINE_MAX_BYTES as u8, 0x42, 0x0C]);
    let _ = emit_mov_imm32(&mut p1, 0xCC, VA_AUTOBOOT_TRAMP_DST);
    let _ = emit_mov_imm32(&mut p1, 0xCD, VA_RAM_TRAMP_SRC);
    emit_call32_abs(&mut p1, VA_FVU_ENTRY, VA_LOADER_MEMCPY);
    let _ = emit_mov_imm32(&mut p1, 0xDC, VA_AUTOBOOT_TRAMP_DST);
    p1.extend_from_slice(&[0xF0, 0xF4]);
    let fail = p1.len();
    p1[bne1 + 1] = u8::try_from(i8::try_from(fail - bne1)?)?;
    p1[bne2 + 1] = u8::try_from(i8::try_from(fail - bne2)?)?;
    p1.extend_from_slice(&[0x00, 0x04]);
    let _ = emit_mov_imm32(&mut p1, 0xDC, VA_LOADER_MEDIA_GATE);
    p1.extend_from_slice(&[0xF0, 0xF4]);
    if p1.len() > TRAMPOLINE_OFFSET {
        bail!(
            "SA11..SA12 unpacker Phase 1 ({} B) exceeds 0x{TRAMPOLINE_OFFSET:X}",
            p1.len()
        );
    }
    hdr[..p1.len()].copy_from_slice(&p1);

    let mut p2 = Vec::with_capacity(TRAMPOLINE_MAX_BYTES);
    let _ = emit_mov_imm32(&mut p2, 0xCC, PROG061_EXPECTED_SIZE as u32);
    p2.extend_from_slice(&[0x42, 0x0C]);
    let _ = emit_mov_imm32(&mut p2, 0xCC, VA_FVU_UNCACHED_DST);
    let _ = emit_mov_imm32(&mut p2, 0xCD, VA_AUTOBOOT_UNPACK_DST);
    emit_call32_abs(&mut p2, VA_AUTOBOOT_TRAMP_DST, VA_LOADER_MEMCPY);
    let _ = emit_mov_imm32(&mut p2, 0xDC, VA_AM34_CHCTR);
    p2.extend_from_slice(&[0xF0, 0x60, 0xFA, 0xE0, 0xFC, 0xFF, 0xF0, 0x70]);
    p2.extend_from_slice(&[0xF0, 0x60, 0xF8, 0xE0, 0x0C, 0xC9, 0xFB]);
    p2.extend_from_slice(&[0xF0, 0x60, 0xF8, 0xE4, 0x30, 0xF0, 0x70]);
    p2.extend_from_slice(&[0xF0, 0x60, 0xF8, 0xE0, 0x0C, 0xC9, 0xFB]);
    emit_add_sp_imm8(&mut p2, 0x20);
    let _ = emit_mov_imm32(&mut p2, 0xDC, VA_FVU_ENTRY);
    p2.extend_from_slice(&[0xF0, 0xF4]);
    if p2.len() > TRAMPOLINE_MAX_BYTES {
        bail!(
            "SA11..SA12 unpacker Phase 2 ({} B) exceeds 0x{TRAMPOLINE_MAX_BYTES:X}",
            p2.len()
        );
    }
    hdr[TRAMPOLINE_OFFSET..TRAMPOLINE_OFFSET + p2.len()].copy_from_slice(&p2);
    hdr[NOR_AUTOBOOT_CAPSULE_MAGIC_OFFSET..SELF_UNPACK_HEADER_BYTES]
        .copy_from_slice(&NOR_AUTOBOOT_CAPSULE_MAGIC_LE.to_le_bytes());
    Ok(hdr)
}

/// Packs a validated pre-FVU SATA HDD autoboot `PROG061` into a universal 256 KiB
/// NOR autoboot SDRAM self-unpacking container (bootable identically via `PANA__SD.FRM` or `SA11..SA12`),
/// leaving the trailing 128 KiB (`0x2_0000..0x4_0000` / `SA13..SA14`) 100% `0xFF`.
pub fn build_nor_autoboot_capsule(autoboot_prog061: &[u8]) -> Result<(Vec<u8>, usize)> {
    if autoboot_prog061.len() != PROG061_EXPECTED_SIZE {
        bail!(
            "Invalid SATA HDD autoboot PROG061 buffer size: {} B (expected {} B)",
            autoboot_prog061.len(),
            PROG061_EXPECTED_SIZE
        );
    }
    if inspect_prog061_sata_bridge_reset_site(autoboot_prog061)?.state
        != SATA_BRIDGE_STATE_WAIT_1000MS
        || inspect_prog061_hdd_autoboot_site(autoboot_prog061)?.state
            != PROG061_HDD_AUTOBOOT_STATE_ENABLED
    {
        bail!("PROG061 payload must carry both 1000ms SATA reset fix and SATA HDD autoboot hook");
    }

    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(autoboot_prog061)?;
    let compressed = encoder.finish()?;
    let sa11_12_compressed_bytes = compressed.len();
    if SELF_UNPACK_HEADER_BYTES + sa11_12_compressed_bytes > SA11_12_END - SA11_12_OFFSET {
        bail!(
            "Compressed PROG061 ({} + {} B) exceeds SA11..SA12 128 KiB window",
            SELF_UNPACK_HEADER_BYTES,
            sa11_12_compressed_bytes
        );
    }
    let hdr = assemble_sa11_12_self_unpacker(sa11_12_compressed_bytes)?;
    let mut out = vec![0xFFu8; PROG061_EXPECTED_SIZE];
    out[..SELF_UNPACK_HEADER_BYTES].copy_from_slice(&hdr);
    out[SELF_UNPACK_HEADER_BYTES..SELF_UNPACK_HEADER_BYTES + sa11_12_compressed_bytes]
        .copy_from_slice(&compressed);
    Ok((out, sa11_12_compressed_bytes))
}

/// If `buf` is a NOR autoboot self-unpacking 256 KiB `PROG061` container, decompresses the inner payload.
#[must_use]
pub fn unpack_nor_autoboot_capsule(buf: &[u8]) -> Option<Vec<u8>> {
    if buf.len() != PROG061_EXPECTED_SIZE {
        return None;
    }
    if buf.get(NOR_AUTOBOOT_CAPSULE_MAGIC_OFFSET..SELF_UNPACK_HEADER_BYTES)?
        != NOR_AUTOBOOT_CAPSULE_MAGIC_LE.to_le_bytes()
    {
        return None;
    }
    let window = SA11_12_END - SA11_12_OFFSET;
    if !buf[window..].iter().all(|&b| b == 0xFF) {
        return None;
    }
    let decoder = ZlibDecoder::new(&buf[SELF_UNPACK_HEADER_BYTES..window]);
    let mut out = Vec::with_capacity(PROG061_EXPECTED_SIZE);
    decoder
        .take((PROG061_EXPECTED_SIZE + 1) as u64)
        .read_to_end(&mut out)
        .ok()?;
    (out.len() == PROG061_EXPECTED_SIZE).then_some(out)
}
