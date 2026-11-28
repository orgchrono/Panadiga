#![deny(unsafe_code)]

//! Multi-device C11 & TypeScript SSOT catalog generator for adaptive `DigaOS` (`12` SoCs, `4` NOR layouts,
//! `31` boards, `19` trains, `89` DIGA models).

use std::collections::BTreeMap;

use serde::Serialize;

use crate::constants::{
    AM34_FLASH_SIZE, AM34_FLASH_UNCACHED_BASE, AM34_NVRAM_UNCACHED_BASE,
    SPANSION_MAIN_SECTOR_SIZE_BYTES,
};
use crate::ssot::registry::{
    EvidenceTier, FirmwareTrainProfile, HardwareProfileRegistry, NorRegionKind,
};

pub(super) use super::device_catalog_render::{
    append_device_catalog_header, append_device_catalog_tables, render_ts_device_catalog_section,
};

pub(super) fn c_escaped(raw: &str) -> String {
    raw.replace('\\', "\\\\").replace('"', "\\\"")
}

const fn tier_code(tier: EvidenceTier) -> u8 {
    match tier {
        EvidenceTier::CommunityUnverified => 0,
        EvidenceTier::ServiceManualOnly => 1,
        EvidenceTier::OfficialFrmVerified => 2,
        EvidenceTier::PhysicalDumpVerified => 3,
        EvidenceTier::BenchVerified => 4,
    }
}

fn fmt_hex_u32(val: u32) -> String {
    format!("0x{val:08X}")
}

#[derive(Serialize)]
pub(super) struct SocCatalogRow {
    pub(super) id: String,
    pub(super) part_number: String,
    pub(super) core_ref: String,
    #[serde(skip_serializing)]
    pub(super) lethal_mmio0_u32: u32,
    pub(super) lethal_mmio0: String,
    pub(super) uart_baud: u32,
    pub(super) nsw5v_hiz_only: bool,
}

#[derive(Serialize)]
pub(super) struct NorLayoutCatalogRow {
    pub(super) id: String,
    pub(super) train_ref: String,
    pub(super) flash_bytes: u32,
    #[serde(skip_serializing)]
    pub(super) ipl_end_u32: u32,
    pub(super) ipl_end_off: String,
    #[serde(skip_serializing)]
    pub(super) bgo_start_u32: u32,
    pub(super) bgo_start_off: String,
    pub(super) bgo_sector_count: u16,
    #[serde(skip_serializing)]
    pub(super) nvram_start_u32: u32,
    pub(super) nvram_start_off: String,
    pub(super) has_main_xip: bool,
    pub(super) has_eemul: bool,
}

#[derive(Serialize)]
pub(super) struct BoardCatalogRow {
    pub(super) id: String,
    pub(super) pcb_code: String,
    pub(super) soc_id: String,
    pub(super) flash_bytes: u32,
    pub(super) p7501_present: bool,
    pub(super) has_hdd: bool,
    pub(super) has_sd: bool,
}

#[derive(Serialize)]
pub(super) struct TrainCatalogRow {
    pub(super) id: String,
    pub(super) soc_core_id: String,
    pub(super) loader_version: String,
    #[serde(skip_serializing)]
    pub(super) prog_load_va_u32: u32,
    pub(super) prog_load_va: String,
    #[serde(skip_serializing)]
    pub(super) main_load_va_u32: u32,
    pub(super) main_load_va: String,
    #[serde(skip_serializing)]
    pub(super) drv_load_va_u32: u32,
    pub(super) drv_load_va: String,
    pub(super) digadiag_raw_bytes: u32,
    pub(super) main_build_count: u16,
    #[serde(skip_serializing)]
    pub(super) bgo_uncached_base_va_u32: u32,
    pub(super) bgo_uncached_base_va: String,
    pub(super) bgo_sector_count: u16,
    pub(super) bgo_first_physical_sa: u16,
    #[serde(skip_serializing)]
    pub(super) eemul_uncached_base_va_u32: u32,
    pub(super) eemul_uncached_base_va: String,
    pub(super) bgo_flags: u8,
}

#[derive(Serialize)]
pub(super) struct ModelCatalogRow {
    pub(super) model_id: String,
    pub(super) series: String,
    pub(super) region_suffix: String,
    pub(super) hw_code: String,
    pub(super) board_idx: u16,
    pub(super) train_idx: u16,
    pub(super) nor_layout_idx: u16,
    pub(super) board_tier: u8,
    pub(super) train_tier: u8,
}

#[derive(Serialize)]
pub(super) struct DeviceCatalogSnapshot {
    pub(super) socs: Vec<SocCatalogRow>,
    pub(super) nor_layouts: Vec<NorLayoutCatalogRow>,
    pub(super) boards: Vec<BoardCatalogRow>,
    pub(super) trains: Vec<TrainCatalogRow>,
    pub(super) models: Vec<ModelCatalogRow>,
}

struct TrainBgoProjection {
    bgo_uncached_base_va: u32,
    bgo_sector_count: u16,
    bgo_first_physical_sa: u16,
    eemul_uncached_base_va: u32,
    bgo_flags: u8,
}

fn spansion_8mb_sa_from_off(off: u32) -> u16 {
    if off < 0x0001_0000 {
        u16::try_from(off >> 13).unwrap_or(0)
    } else {
        7u16.saturating_add(u16::try_from(off >> 16).unwrap_or(0))
    }
}

fn derive_train_bgo_projection(
    train: &FirmwareTrainProfile,
    nor_layouts: &[NorLayoutCatalogRow],
) -> TrainBgoProjection {
    if let Some(layout) = nor_layouts
        .iter()
        .find(|l| l.train_ref == train.id && l.bgo_sector_count > 0 && !l.has_main_xip)
    {
        let eemul_va = if layout.has_eemul {
            AM34_FLASH_UNCACHED_BASE | layout.nvram_start_u32
        } else {
            0
        };
        if layout.flash_bytes == AM34_FLASH_SIZE && layout.bgo_start_u32 >= 0x0001_0000 {
            let has_sa11 = u8::from(layout.bgo_start_u32 == 0x0013_0000) << 1;
            return TrainBgoProjection {
                bgo_uncached_base_va: AM34_FLASH_UNCACHED_BASE | layout.bgo_start_u32,
                bgo_sector_count: layout.bgo_sector_count,
                bgo_first_physical_sa: spansion_8mb_sa_from_off(layout.bgo_start_u32),
                eemul_uncached_base_va: eemul_va,
                bgo_flags: 0x01 | has_sa11,
            };
        }
        if layout.flash_bytes == 0x0040_0000 {
            return TrainBgoProjection {
                bgo_uncached_base_va: AM34_FLASH_UNCACHED_BASE | layout.bgo_start_u32,
                bgo_sector_count: layout.bgo_sector_count,
                bgo_first_physical_sa: u16::try_from(layout.bgo_start_u32 >> 16).unwrap_or(0),
                eemul_uncached_base_va: eemul_va,
                bgo_flags: 0x01,
            };
        }
    }

    let first_native_va = train
        .main_builds
        .iter()
        .find_map(|m| m.native_bgo_flash_base_va);
    match first_native_va {
        Some(0x8413_0000) => TrainBgoProjection {
            bgo_uncached_base_va: 0x8413_0000,
            bgo_sector_count: 45,
            bgo_first_physical_sa: spansion_8mb_sa_from_off(0x0013_0000),
            eemul_uncached_base_va: AM34_NVRAM_UNCACHED_BASE,
            bgo_flags: 0x03,
        },
        Some(0x8472_0000) => TrainBgoProjection {
            bgo_uncached_base_va: 0x8472_0000,
            bgo_sector_count: 13,
            bgo_first_physical_sa: spansion_8mb_sa_from_off(0x0072_0000),
            eemul_uncached_base_va: AM34_NVRAM_UNCACHED_BASE,
            bgo_flags: 0x01,
        },
        Some(0x8420_0000) => TrainBgoProjection {
            bgo_uncached_base_va: 0x8420_0000,
            bgo_sector_count: 31,
            bgo_first_physical_sa: 32,
            eemul_uncached_base_va: 0x843F_0000,
            bgo_flags: 0x01,
        },
        _ => TrainBgoProjection {
            bgo_uncached_base_va: 0,
            bgo_sector_count: 0,
            bgo_first_physical_sa: 0,
            eemul_uncached_base_va: 0,
            bgo_flags: 0,
        },
    }
}

pub(super) fn collect_device_catalog() -> DeviceCatalogSnapshot {
    let reg = HardwareProfileRegistry::builtin();
    let b = reg.bundle();
    let sector_bytes = u32::try_from(SPANSION_MAIN_SECTOR_SIZE_BYTES).unwrap_or(65_536);

    let socs = b
        .socs
        .values()
        .map(|s| {
            let lethal = s.lethal_mmio.first().copied().unwrap_or(0);
            SocCatalogRow {
                id: s.id.clone(),
                part_number: s.part_number.clone(),
                core_ref: s.core_ref.clone(),
                lethal_mmio0_u32: lethal,
                lethal_mmio0: fmt_hex_u32(lethal),
                uart_baud: s.p7501_uart_baud,
                nsw5v_hiz_only: s.p7501_nsw5v_hiz_only,
            }
        })
        .collect();

    let mut nor_index: BTreeMap<&str, u16> = BTreeMap::new();
    let nor_layouts: Vec<NorLayoutCatalogRow> = b
        .nor_layouts
        .values()
        .enumerate()
        .map(|(idx, l)| {
            nor_index.insert(l.id.as_str(), u16::try_from(idx).unwrap_or(0xFFFF));
            let flash_bytes = b.flash_chips.get(&l.flash_ref).map_or(0, |f| f.total_bytes);
            let ipl_end = l
                .find_region(NorRegionKind::Ipl)
                .map_or(0, |r| r.end_offset);
            let (bgo_start, bgo_sectors) =
                l.find_region(NorRegionKind::Bgo).map_or((0, 0u16), |r| {
                    let span = (r.end_offset.saturating_add(1)).saturating_sub(r.start_offset);
                    (
                        r.start_offset,
                        u16::try_from(span / sector_bytes).unwrap_or(0),
                    )
                });
            let nvram_start = l
                .find_region(NorRegionKind::Eemul)
                .or_else(|| l.find_region(NorRegionKind::VendorNvram))
                .map_or(0, |r| r.start_offset);
            NorLayoutCatalogRow {
                id: l.id.clone(),
                train_ref: l.train_ref.clone(),
                flash_bytes,
                ipl_end_u32: ipl_end,
                ipl_end_off: fmt_hex_u32(ipl_end),
                bgo_start_u32: bgo_start,
                bgo_start_off: fmt_hex_u32(bgo_start),
                bgo_sector_count: bgo_sectors,
                nvram_start_u32: nvram_start,
                nvram_start_off: fmt_hex_u32(nvram_start),
                has_main_xip: l.find_region(NorRegionKind::MainXip).is_some(),
                has_eemul: l.find_region(NorRegionKind::Eemul).is_some(),
            }
        })
        .collect();

    let mut board_index: BTreeMap<&str, u16> = BTreeMap::new();
    let boards = b
        .boards
        .values()
        .enumerate()
        .map(|(idx, brd)| {
            board_index.insert(brd.id.as_str(), u16::try_from(idx).unwrap_or(0xFFFF));
            BoardCatalogRow {
                id: brd.id.clone(),
                pcb_code: brd.pcb_code.clone(),
                soc_id: brd.soc_ref.clone().unwrap_or_default(),
                flash_bytes: brd
                    .flash_ref
                    .as_deref()
                    .and_then(|id| b.flash_chips.get(id))
                    .map_or(0, |f| f.total_bytes),
                p7501_present: brd.p7501_header_present,
                has_hdd: brd.has_hdd_interface,
                has_sd: brd.has_sd_slot,
            }
        })
        .collect();

    let mut train_index: BTreeMap<&str, u16> = BTreeMap::new();
    let trains = b
        .firmware_trains
        .values()
        .enumerate()
        .map(|(idx, t)| {
            train_index.insert(t.id.as_str(), u16::try_from(idx).unwrap_or(0xFFFF));
            let prog = t.prog_load_va.unwrap_or(0);
            let main = t.main_load_va.unwrap_or(0);
            let drv = t.drv_load_va.unwrap_or(0);
            let bgo = derive_train_bgo_projection(t, &nor_layouts);
            TrainCatalogRow {
                id: t.id.clone(),
                soc_core_id: t.soc_core_ref.clone().unwrap_or_default(),
                loader_version: t.loader_version.clone(),
                prog_load_va_u32: prog,
                prog_load_va: fmt_hex_u32(prog),
                main_load_va_u32: main,
                main_load_va: fmt_hex_u32(main),
                drv_load_va_u32: drv,
                drv_load_va: fmt_hex_u32(drv),
                digadiag_raw_bytes: t.digadiag_raw_bytes.unwrap_or(0),
                main_build_count: u16::try_from(t.main_builds.len()).unwrap_or(0),
                bgo_uncached_base_va_u32: bgo.bgo_uncached_base_va,
                bgo_uncached_base_va: fmt_hex_u32(bgo.bgo_uncached_base_va),
                bgo_sector_count: bgo.bgo_sector_count,
                bgo_first_physical_sa: bgo.bgo_first_physical_sa,
                eemul_uncached_base_va_u32: bgo.eemul_uncached_base_va,
                eemul_uncached_base_va: fmt_hex_u32(bgo.eemul_uncached_base_va),
                bgo_flags: bgo.bgo_flags,
            }
        })
        .collect();

    let models = reg
        .list_models()
        .iter()
        .map(|m| ModelCatalogRow {
            model_id: m.manifest.model_id.clone(),
            series: m.manifest.series.clone(),
            region_suffix: m.manifest.region_suffix.clone().unwrap_or_default(),
            hw_code: m.manifest.hw_code.clone().unwrap_or_default(),
            board_idx: m
                .manifest
                .board_ref
                .as_deref()
                .and_then(|id| board_index.get(id).copied())
                .unwrap_or(0xFFFF),
            train_idx: m
                .manifest
                .train_ref
                .as_deref()
                .and_then(|id| train_index.get(id).copied())
                .unwrap_or(0xFFFF),
            nor_layout_idx: m
                .manifest
                .nor_layout_ref
                .as_deref()
                .and_then(|id| nor_index.get(id).copied())
                .unwrap_or(0xFFFF),
            board_tier: tier_code(m.manifest.claims.board.tier),
            train_tier: tier_code(m.manifest.claims.train.tier),
        })
        .collect();

    DeviceCatalogSnapshot {
        socs,
        nor_layouts,
        boards,
        trains,
        models,
    }
}
