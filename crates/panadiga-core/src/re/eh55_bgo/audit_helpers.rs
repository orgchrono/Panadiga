#![deny(unsafe_code)]

//! Low-level L2P, sector offset, migration bitmap, and 1->0 compatibility helpers for BGO FTL.

use std::collections::BTreeMap;

use anyhow::Result;

#[cfg(test)]
use crate::constants::AM34_FLASH_SIZE;

pub use super::geometry::{BgoParseError, BgoSectorGeometry};

pub(super) fn read_le_u16(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([buf[off], buf[off + 1]])
}

/// Translates a physical Spansion sector index (`26..=70`) into its byte offset inside an 8 MiB NOR dump.
pub fn eh55_bgo_sector_offset(sa: usize) -> Result<usize> {
    BgoSectorGeometry::eh55_default().sector_offset(sa)
}

/// Returns `true` when the sector at `base` carries a consistent `0xF101` P1 signature and 0x100-byte zero marker.
#[must_use]
pub fn is_active_bgo_p1_sector(nor: &[u8], base: usize) -> bool {
    if base.checked_add(0x200).is_none_or(|end| end > nor.len()) {
        return false;
    }
    let w0 = read_le_u16(nor, base + 4);
    w0 == 0xF101
        && (0..4).all(|i| read_le_u16(nor, base + 4 + i * 4) == 0xF101)
        && nor[base + 0x100..base + 0x200].iter().all(|&b| b == 0)
}

/// Evaluates the highest uncommitted migration bitmap slot (`fun_50423540`) at `buf[off..off+38]`.
#[must_use]
pub fn eval_bgo_migration_index(buf: &[u8], off: usize) -> Option<usize> {
    if off.checked_add(38).is_none_or(|end| end > buf.len()) {
        return None;
    }
    let w0 = read_le_u16(buf, off);
    let w1 = read_le_u16(buf, off + 2);
    let w2 = read_le_u16(buf, off + 4);
    let w3 = read_le_u16(buf, off + 6);
    let mask = (!(w0 | w1 | w2)) & w3 & 0x7FFF;
    if mask == 0 {
        return None;
    }
    let bit = 15 - mask.leading_zeros() as usize;
    if bit >= 15 {
        return None;
    }
    for u in (bit + 1)..15 {
        if read_le_u16(buf, off + 8 + u * 2) != 0xFFFF {
            return None;
        }
    }
    Some(bit)
}

/// Resolves the migration target physical sector word (`fun_5042283d`) or `0xFFFF` if none.
#[must_use]
pub fn eval_bgo_migration_target(buf: &[u8], off: usize) -> u16 {
    match eval_bgo_migration_index(buf, off) {
        Some(idx)
            if idx < 15
                && off
                    .checked_add(8 + idx * 2 + 2)
                    .is_some_and(|e| e <= buf.len()) =>
        {
            read_le_u16(buf, off + 8 + idx * 2)
        }
        _ => 0xFFFF,
    }
}

/// Decodes the 4-bit status nibble of a BGO Partition-1 (`0xF101`) L2P slot (`8 == valid`).
pub(crate) fn p1_slot_state(b: &[u8], s: usize, t2: u16) -> u8 {
    if t2 == 0 {
        return 0;
    }
    (((b[3] >> s) & 1) << 3)
        | (((b[2] >> s) & 1) << 2)
        | (((b[1] >> s) & 1) << 1)
        | ((b[0] >> s) & 1)
}

/// Parses active L2P page-to-slot mappings across all `0xF101` BGO Partition-1 sectors in `geom`.
pub fn parse_bgo_l2p_with_geometry(
    nor: &[u8],
    geom: &BgoSectorGeometry,
) -> Result<BTreeMap<u16, u16>> {
    if geom.sector_stride < 0x1_0000 {
        anyhow::bail!(
            "Invalid BGO sector stride {} B (expected >= 65536 B)",
            geom.sector_stride
        );
    }
    if nor.len() != geom.expected_flash_bytes {
        return Err(BgoParseError::InvalidImageLength {
            expected: geom.expected_flash_bytes,
            actual: nor.len(),
        }
        .into());
    }
    let mut l2p = BTreeMap::new();
    for sa in geom.first_sa..=geom.last_sa {
        let base = geom.sector_offset(sa)?;
        if !is_active_bgo_p1_sector(nor, base) {
            continue;
        }
        for sp in 2..256usize {
            let off = base + sp * 0x100;
            let b = &nor[off..off + 4];
            if b == [0xFF, 0xFF, 0xFF, 0xFF] {
                continue;
            }
            for s in 0..7usize {
                let soff = off + 4 + s * 0x24;
                let tid = read_le_u16(nor, soff);
                let t2 = read_le_u16(nor, soff + 2);
                if p1_slot_state(b, s, t2) == 8 {
                    for i in 0..16u16 {
                        let w = read_le_u16(nor, soff + 4 + usize::from(i) * 2);
                        let pid = tid.wrapping_mul(16).wrapping_add(i);
                        if l2p.insert(pid, w).is_some() {
                            return Err(BgoParseError::DuplicateActiveL2pMapping { pid }.into());
                        }
                    }
                }
            }
        }
    }
    Ok(l2p)
}

/// Parses active L2P page-to-slot mappings by scanning all active `0xF101` Partition-1 sectors in EH55 `SA26..=SA70`.
pub fn parse_eh55_bgo_l2p(nor_8mb: &[u8]) -> Result<BTreeMap<u16, u16>> {
    parse_bgo_l2p_with_geometry(nor_8mb, &BgoSectorGeometry::eh55_default())
}

/// Verifies that every byte transition `orig -> target` satisfies pure NOR `1 -> 0` programming (`(o & n) == n`).
pub fn verify_nor_one_to_zero_compatible(orig: &[u8], target: &[u8]) -> Result<usize> {
    if orig.len() != target.len() {
        return Err(BgoParseError::BufferLengthMismatch {
            orig: orig.len(),
            target: target.len(),
        }
        .into());
    }
    let mut modified = 0usize;
    for (idx, (&o, &n)) in orig.iter().zip(target.iter()).enumerate() {
        if (o & n) != n {
            return Err(BgoParseError::NorZeroToOneViolation {
                offset: idx,
                old: o,
                new: n,
            }
            .into());
        }
        if o != n {
            modified += 1;
        }
    }
    Ok(modified)
}

/// Reads the live 512-byte BGO payload page for logical `pid` if both L2P and F2 tag match.
pub(crate) fn read_bgo_page<'a>(
    nor_8mb: &'a [u8],
    l2p: &BTreeMap<u16, u16>,
    f2_bases: &BTreeMap<u16, usize>,
    pid: u16,
) -> Option<&'a [u8]> {
    let &w = l2p.get(&pid)?;
    if w == 0xFFFF {
        return None;
    }
    let fid = w >> 8;
    let slot = usize::from(w & 0xFF) >> 1;
    if slot >= 126 {
        return None;
    }
    let &base = f2_bases.get(&fid)?;
    let tag_pid = read_le_u16(nor_8mb, base + 0x200 + slot * 4);
    if tag_pid != pid {
        return None;
    }
    let poff = base + 0x400 + slot * 0x200;
    nor_8mb.get(poff..poff + 0x200)
}

pub(super) use super::nfd_dir::{
    collect_f2_bases, find_nfd_dir_entry, read_primary_fat, resolve_nfd_file_page_pid,
};

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn test_dynamic_p1_0xf101_discovery_on_shifted_sectors() {
        let mut nor = vec![0xFFu8; AM34_FLASH_SIZE as usize];
        for (sa, tid, slot_val) in [(35usize, 0u16, 0x0204u16), (50usize, 1u16, 0x0306u16)] {
            let base = eh55_bgo_sector_offset(sa).unwrap();
            for i in 0..4 {
                nor[base + 4 + i * 4..base + 6 + i * 4].copy_from_slice(&0xF101u16.to_le_bytes());
            }
            nor[base + 0x100..base + 0x200].fill(0x00);
            let sp = base + 2 * 0x100;
            nor[sp..sp + 4].copy_from_slice(&[0x00, 0x00, 0x00, 0x01]);
            let soff = sp + 4;
            nor[soff..soff + 2].copy_from_slice(&tid.to_le_bytes());
            nor[soff + 2..soff + 4].copy_from_slice(&0xFFFFu16.to_le_bytes());
            nor[soff + 4..soff + 6].copy_from_slice(&slot_val.to_le_bytes());
        }
        let l2p = parse_eh55_bgo_l2p(&nor).unwrap();
        assert_eq!(l2p.get(&0x0000), Some(&0x0204));
        assert_eq!(l2p.get(&0x0010), Some(&0x0306));
    }

    #[test]
    fn resolve_nfd_file_page_pid_walks_repaired_nor_fat_chains() {
        let nor_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../firmware_and_images/eh55_nor_8mb_ic5001_repaired.bin");
        if !nor_path.is_file() {
            return;
        }
        let nor = std::fs::read(&nor_path).unwrap();
        let geom = BgoSectorGeometry::eh55_default();
        assert_eq!(
            resolve_nfd_file_page_pid(&nor, &geom, "config1", 0).unwrap(),
            0x0018
        );
        assert_eq!(
            resolve_nfd_file_page_pid(&nor, &geom, "config1", 9).unwrap(),
            0x000C
        );
        assert_eq!(
            resolve_nfd_file_page_pid(&nor, &geom, "update", 0).unwrap(),
            0x000D
        );
    }

    #[test]
    fn bgo_parse_error_and_overflow_safe_bounds_fail_closed() {
        assert!(!is_active_bgo_p1_sector(&[0u8; 64], usize::MAX - 8));
        assert_eq!(eval_bgo_migration_index(&[0u8; 64], usize::MAX - 4), None);

        let err_sa = eh55_bgo_sector_offset(999).unwrap_err();
        assert!(matches!(
            err_sa.downcast_ref::<BgoParseError>(),
            Some(BgoParseError::SectorOutOfRange { sa: 999, .. })
        ));

        let err_nor = verify_nor_one_to_zero_compatible(&[0x0F], &[0xF0]).unwrap_err();
        assert_eq!(
            err_nor.downcast_ref::<BgoParseError>(),
            Some(&BgoParseError::NorZeroToOneViolation {
                offset: 0,
                old: 0x0F,
                new: 0xF0
            })
        );
    }
}
