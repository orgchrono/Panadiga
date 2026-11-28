#![deny(unsafe_code)]

//! Partition-2 (`0xF2xx`) sector indexing, Primary FAT chain traversal, and NFD directory helpers.

use std::collections::BTreeMap;

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use crate::crypto::codec::extract_c_ascii;

use super::audit_helpers::{
    BgoParseError, BgoSectorGeometry, eval_bgo_migration_target, parse_bgo_l2p_with_geometry,
    read_bgo_page, read_le_u16,
};

/// Decoded 16-byte NFD directory entry inside `PID 0x0F02..=0x0F04`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NfdDirEntry {
    pub dir_pid: u16,
    pub slot_idx: usize,
    pub name: String,
    pub byte_size: u32,
    pub start_pid: u16,
}

/// Collects valid `0xF2xx` Partition-2 sector bases (`fid -> flash_offset`) in `geom`.
pub(crate) fn collect_f2_bases(
    nor: &[u8],
    geom: &BgoSectorGeometry,
) -> Result<BTreeMap<u16, usize>> {
    if nor.len() != geom.expected_flash_bytes {
        return Err(BgoParseError::InvalidImageLength {
            expected: geom.expected_flash_bytes,
            actual: nor.len(),
        }
        .into());
    }
    let mut f2_bases = BTreeMap::new();
    let max_f2_word = 0xF200u16.saturating_add(geom.expected_p2_count as u16);
    for sa in geom.first_sa..=geom.last_sa {
        let base = geom.sector_offset(sa)?;
        let w0 = read_le_u16(nor, base + 4);
        let consistent = (0..4).all(|i| read_le_u16(nor, base + 4 + i * 4) == w0);
        let zero_marker_ok = nor[base + 0x100..base + 0x200].iter().all(|&b| b == 0);
        let mig_target = eval_bgo_migration_target(nor, base + 0x14);
        if consistent
            && zero_marker_ok
            && (0xF201..=max_f2_word).contains(&w0)
            && mig_target == 0xFFFF
        {
            let fid = w0 & 0xFF;
            if f2_bases.insert(fid, base).is_some() {
                bail!("Duplicate active Partition-2 sector ID 0xF2{fid:02X} at SA{sa}");
            }
        }
    }
    Ok(f2_bases)
}

/// Concatenates the 15 Primary NFD FAT pages (`0x0F07..=0x0F15`), failing closed if any is absent.
pub(crate) fn read_primary_fat(
    nor: &[u8],
    l2p: &BTreeMap<u16, u16>,
    f2_bases: &BTreeMap<u16, usize>,
) -> Result<Vec<u8>> {
    let mut fat = Vec::with_capacity(15 * 0x200);
    for idx in 0..15u16 {
        let fat_pid = 0x0F07 + idx;
        let pg = read_bgo_page(nor, l2p, f2_bases, fat_pid)
            .ok_or_else(|| anyhow::anyhow!("Missing BGO Primary FAT page 0x{fat_pid:04X}"))?;
        fat.extend_from_slice(pg);
    }
    Ok(fat)
}

/// Scans `PID 0x0F02`, `0x0F03`, and `0x0F04` (`16` entries x `16` bytes) for `target_name`.
#[must_use]
pub fn find_nfd_dir_entry(
    nor: &[u8],
    l2p: &BTreeMap<u16, u16>,
    f2_bases: &BTreeMap<u16, usize>,
    target_name: &str,
) -> Option<NfdDirEntry> {
    for dir_pid in [0x0F02u16, 0x0F03, 0x0F04] {
        let Some(dp) = read_bgo_page(nor, l2p, f2_bases, dir_pid) else {
            continue;
        };
        for slot_idx in 0..16usize {
            let ent = &dp[slot_idx * 16..(slot_idx + 1) * 16];
            if ent[0] == 0 || ent[0] == 0xFF {
                continue;
            }
            let name = extract_c_ascii(&ent[..8]);
            if name == target_name {
                return Some(NfdDirEntry {
                    dir_pid,
                    slot_idx,
                    name,
                    byte_size: u32::from_le_bytes([ent[8], ent[9], ent[10], ent[11]]),
                    start_pid: read_le_u16(ent, 12),
                });
            }
        }
    }
    None
}

/// Resolves the logical BGO page ID for `filename` at `page_index` by walking the Primary FAT.
pub fn resolve_nfd_file_page_pid(
    nor: &[u8],
    geom: &BgoSectorGeometry,
    filename: &str,
    page_index: usize,
) -> Result<u16> {
    let l2p = parse_bgo_l2p_with_geometry(nor, geom)?;
    let f2_bases = collect_f2_bases(nor, geom)?;
    let entry = find_nfd_dir_entry(nor, &l2p, &f2_bases, filename)
        .ok_or_else(|| anyhow::anyhow!("BGO NFD file '{filename}' not found in directory"))?;
    let total_pages = (entry.byte_size as usize).div_ceil(0x200);
    if page_index >= total_pages {
        bail!(
            "BGO NFD file '{filename}' page index {page_index} out of bounds (pages={total_pages}, size={})",
            entry.byte_size
        );
    }
    let fat = read_primary_fat(nor, &l2p, &f2_bases)?;
    let mut cur = entry.start_pid;
    for step in 0..page_index {
        let off = usize::from(cur.saturating_sub(1)) * 2;
        if cur == 0 || cur == 0xFFFF || cur == 0xFFED || off + 2 > fat.len() {
            bail!("Broken BGO FAT chain for '{filename}' at hop {step}: cur=0x{cur:04X}");
        }
        cur = read_le_u16(&fat, off);
    }
    if cur == 0 || cur == 0xFFFF || cur == 0xFFED {
        bail!("Invalid resolved PID 0x{cur:04X} for '{filename}' page {page_index}");
    }
    Ok(cur)
}
