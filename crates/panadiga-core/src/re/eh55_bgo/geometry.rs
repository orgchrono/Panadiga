#![deny(unsafe_code)]

//! Typed BGO errors and physical/SSOT sector geometry resolution (`SA26..=SA70` default on DMR-EH55).

use std::collections::BTreeMap;

use anyhow::Result;

use crate::constants::{AM34_EH55_FLASH_BGO_BASE, AM34_FLASH_SIZE, AM34_FLASH_UNCACHED_BASE};

use super::audit_helpers::is_active_bgo_p1_sector;
use super::{
    EH55_BGO_EXPECTED_P2_COUNT, EH55_BGO_FIRST_SA, EH55_BGO_LAST_SA, EH55_BGO_MAX_PID,
    EH55_BGO_SECTOR_STRIDE,
};

/// Typed errors returned by BGO FTL L2P geometry, sector indexing, and 1->0 verification helpers.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BgoParseError {
    #[error("Expected {expected}-byte NOR dump, got {actual}")]
    InvalidImageLength { expected: usize, actual: usize },
    #[error("BGO sector SA{sa} outside valid range SA{first_sa}..=SA{last_sa}")]
    SectorOutOfRange {
        sa: usize,
        first_sa: usize,
        last_sa: usize,
    },
    #[error("Duplicate active BGO L2P mapping for pid 0x{pid:04X}")]
    DuplicateActiveL2pMapping { pid: u16 },
    #[error("NOR compatibility buffer length mismatch: orig={orig} vs target={target}")]
    BufferLengthMismatch { orig: usize, target: usize },
    #[error("0->1 NOR bit violation at offset 0x{offset:06X}: old=0x{old:02X}, new=0x{new:02X}")]
    NorZeroToOneViolation { offset: usize, old: u8, new: u8 },
}

/// Parameterized NOR BGO FTL geometry (defaults to DMR-EH55 `SA26..=SA70` in 8 MiB flash).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BgoSectorGeometry {
    pub first_sa: usize,
    pub last_sa: usize,
    pub base_offset: usize,
    pub sector_stride: usize,
    pub expected_flash_bytes: usize,
    pub expected_p2_count: usize,
    pub max_pid: u16,
}

impl BgoSectorGeometry {
    /// Returns the verified Panasonic DMR-EH55 (`Loader ver0.61`) 45-sector BGO geometry.
    #[must_use]
    pub const fn eh55_default() -> Self {
        Self {
            first_sa: EH55_BGO_FIRST_SA,
            last_sa: EH55_BGO_LAST_SA,
            base_offset: (AM34_EH55_FLASH_BGO_BASE - AM34_FLASH_UNCACHED_BASE) as usize,
            sector_stride: EH55_BGO_SECTOR_STRIDE,
            expected_flash_bytes: AM34_FLASH_SIZE as usize,
            expected_p2_count: EH55_BGO_EXPECTED_P2_COUNT,
            max_pid: EH55_BGO_MAX_PID,
        }
    }

    /// Derives [`BgoSectorGeometry`] dynamically from a resolved SSOT hardware profile.
    pub fn from_resolved_profile(resolved: &crate::ssot::ResolvedModelProfile) -> Result<Self> {
        let chip = resolved.flash_chip.as_ref().ok_or_else(|| {
            anyhow::anyhow!(
                "Profile '{}' does not define flash_chip metadata",
                resolved.manifest.model_id
            )
        })?;
        let layout = resolved.nor_layout.as_ref().ok_or_else(|| {
            anyhow::anyhow!(
                "Profile '{}' does not define nor_layout regions",
                resolved.manifest.model_id
            )
        })?;
        let bgo = layout
            .find_region(crate::ssot::NorRegionKind::Bgo)
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "Profile '{}' does not contain a BGO NOR region",
                    resolved.manifest.model_id
                )
            })?;
        let (first_u32, last_u32) =
            crate::ssot::sector_range_for_aligned_span(chip, bgo.start_offset, bgo.end_offset)?;
        let sectors = crate::ssot::derive_sector_table(chip)?;
        let first_sa = first_u32 as usize;
        let last_sa = last_u32 as usize;
        let sector_stride = sectors
            .get(first_sa)
            .map(|s| s.size_bytes as usize)
            .ok_or_else(|| anyhow::anyhow!("Derived BGO SA{first_sa} missing from sector table"))?;
        if sectors[first_sa..=last_sa]
            .iter()
            .any(|s| s.size_bytes as usize != sector_stride)
        {
            anyhow::bail!(
                "Profile '{}' BGO span SA{first_sa}..=SA{last_sa} has non-uniform sector stride",
                resolved.manifest.model_id
            );
        }
        let total_bgo_sectors = last_sa - first_sa + 1;
        let expected_p2_count = if total_bgo_sectors >= 5 {
            total_bgo_sectors - 5
        } else {
            total_bgo_sectors.saturating_sub(1)
        };
        let max_pid = bgo.bgo_max_pid.unwrap_or_else(|| {
            (expected_p2_count.saturating_mul(126)).min(usize::from(u16::MAX - 1)) as u16
        });
        Ok(Self {
            first_sa,
            last_sa,
            base_offset: usize::try_from(bgo.start_offset)?,
            sector_stride,
            expected_flash_bytes: usize::try_from(chip.total_bytes)?,
            expected_p2_count,
            max_pid,
        })
    }

    /// Resolves a model profile by ID (e.g. `"DMR-EH55"`) from [`HardwareProfileRegistry`]
    /// and computes its runtime [`BgoSectorGeometry`].
    pub fn from_model_profile(model_id: &str) -> Result<Self> {
        let resolved = crate::ssot::HardwareProfileRegistry::builtin().resolve_model(model_id)?;
        Self::from_resolved_profile(&resolved)
    }

    /// Collects distinct SSOT BGO layouts matching `flash_len` (without silent model fallback).
    fn distinct_bgo_profiles_for_flash_size(
        flash_len: usize,
    ) -> Result<Vec<crate::ssot::ResolvedModelProfile>> {
        let reg = crate::ssot::HardwareProfileRegistry::builtin();
        let mut by_layout: BTreeMap<String, crate::ssot::ResolvedModelProfile> = BTreeMap::new();
        for m in reg.list_models() {
            let matches_len = m
                .flash_chip
                .as_ref()
                .is_some_and(|c| c.total_bytes as usize == flash_len);
            if !matches_len {
                continue;
            }
            let Some(layout_id) = m
                .nor_layout
                .as_ref()
                .filter(|l| l.find_region(crate::ssot::NorRegionKind::Bgo).is_some())
                .map(|l| l.id.clone())
            else {
                continue;
            };
            if let Some(existing) = by_layout.get_mut(&layout_id) {
                let pick_new = (
                    m.manifest.claims.nor_layout.tier,
                    m.manifest
                        .model_id
                        .eq_ignore_ascii_case(crate::constants::DEFAULT_MODEL_ID),
                ) > (
                    existing.manifest.claims.nor_layout.tier,
                    existing
                        .manifest
                        .model_id
                        .eq_ignore_ascii_case(crate::constants::DEFAULT_MODEL_ID),
                );
                if pick_new {
                    *existing = m;
                }
            } else {
                by_layout.insert(layout_id, m);
            }
        }
        if by_layout.is_empty() {
            anyhow::bail!("No SSOT model profile with BGO region matches {flash_len}-byte NOR");
        }
        Ok(by_layout.into_values().collect())
    }

    /// Resolves a runtime [`BgoSectorGeometry`] ONLY when `flash_len` maps unambiguously to 1 SSOT BGO layout.
    pub fn for_flash_size(flash_len: usize) -> Result<Self> {
        let layouts = Self::distinct_bgo_profiles_for_flash_size(flash_len)?;
        if layouts.len() > 1 {
            let names: Vec<&str> = layouts
                .iter()
                .filter_map(|m| m.nor_layout.as_ref().map(|l| l.id.as_str()))
                .collect();
            anyhow::bail!(
                "Ambiguous {flash_len}-byte NOR matches {} distinct SSOT BGO layouts [{}]; specify model_id or use detect_for_nor_bytes()",
                layouts.len(),
                names.join(", ")
            );
        }
        Self::from_resolved_profile(&layouts[0])
    }

    /// Resolves BGO geometry for raw `nor` bytes by rejecting ambiguous sizes unless content uniquely matches 1 SSOT BGO `0xF101` Partition-1 signature.
    pub fn detect_for_nor_bytes(nor: &[u8]) -> Result<Self> {
        let layouts = Self::distinct_bgo_profiles_for_flash_size(nor.len())?;
        if layouts.len() == 1 {
            return Self::from_resolved_profile(&layouts[0]);
        }
        let mut matched: Vec<Self> = Vec::new();
        for profile in &layouts {
            if let Ok(geom) = Self::from_resolved_profile(profile)
                && (geom.first_sa..=geom.last_sa).any(|sa| {
                    geom.sector_offset(sa)
                        .is_ok_and(|b| is_active_bgo_p1_sector(nor, b))
                })
            {
                matched.push(geom);
            }
        }
        match matched.len() {
            1 => Ok(matched[0]),
            0 => anyhow::bail!(
                "Ambiguous {}-byte NOR matches {} distinct SSOT BGO layouts and contains no active 0xF101 signature; specify model_id explicitly",
                nor.len(),
                layouts.len()
            ),
            count => anyhow::bail!(
                "Ambiguous {}-byte NOR matched 0xF101 signatures across {count} distinct BGO layouts; specify model_id explicitly",
                nor.len()
            ),
        }
    }

    /// Translates a physical sector index inside `[first_sa..=last_sa]` to its NOR byte offset.
    pub fn sector_offset(&self, sa: usize) -> Result<usize> {
        if !(self.first_sa..=self.last_sa).contains(&sa) {
            return Err(BgoParseError::SectorOutOfRange {
                sa,
                first_sa: self.first_sa,
                last_sa: self.last_sa,
            }
            .into());
        }
        Ok(self.base_offset + (sa - self.first_sa) * self.sector_stride)
    }
}

impl Default for BgoSectorGeometry {
    fn default() -> Self {
        Self::eh55_default()
    }
}
