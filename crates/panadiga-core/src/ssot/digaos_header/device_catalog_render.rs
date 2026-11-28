#![deny(unsafe_code)]

//! C11 header/table and TypeScript serialization for the multi-device `DigaOS` SSOT catalog.

use std::fmt::Write as _;

use super::device_catalog_gen::{c_escaped, collect_device_catalog};

/// Appends multi-device C11 array counts, struct declarations, and `extern` table declarations to `digaos_ssot.h`.
pub(super) fn append_device_catalog_header(out: &mut String) {
    let snap = collect_device_catalog();
    let _ = writeln!(
        out,
        "\n#define DIGAOS_SSOT_SOC_COUNT           {}u\n\
         #define DIGAOS_SSOT_NOR_LAYOUT_COUNT    {}u\n\
         #define DIGAOS_SSOT_BOARD_COUNT         {}u\n\
         #define DIGAOS_SSOT_TRAIN_COUNT         {}u\n\
         #define DIGAOS_SSOT_MODEL_COUNT         {}u\n\
         #define DIGAOS_SSOT_NONE_INDEX          0xFFFFu\n\n\
         typedef struct digaos_soc_entry_s {{\n\
         \x20   const char *id;\n\
         \x20   const char *part_number;\n\
         \x20   const char *core_ref;\n\
         \x20   uint32_t lethal_mmio0;\n\
         \x20   uint32_t uart_baud;\n\
         \x20   uint8_t nsw5v_hiz_only;\n\
         }} digaos_soc_entry_t;\n\n\
         typedef struct digaos_nor_layout_entry_s {{\n\
         \x20   const char *id;\n\
         \x20   const char *train_ref;\n\
         \x20   uint32_t flash_bytes;\n\
         \x20   uint32_t ipl_end_off;\n\
         \x20   uint32_t bgo_start_off;\n\
         \x20   uint16_t bgo_sector_count;\n\
         \x20   uint32_t nvram_start_off;\n\
         \x20   uint8_t has_main_xip;\n\
         \x20   uint8_t has_eemul;\n\
         }} digaos_nor_layout_entry_t;\n\n\
         typedef struct digaos_board_entry_s {{\n\
         \x20   const char *id;\n\
         \x20   const char *pcb_code;\n\
         \x20   const char *soc_id;\n\
         \x20   uint32_t flash_bytes;\n\
         \x20   uint8_t p7501_present;\n\
         \x20   uint8_t has_hdd;\n\
         \x20   uint8_t has_sd;\n\
         }} digaos_board_entry_t;\n\n\
         typedef struct digaos_train_entry_s {{\n\
         \x20   const char *id;\n\
         \x20   const char *soc_core_id;\n\
         \x20   const char *loader_version;\n\
         \x20   uint32_t prog_load_va;\n\
         \x20   uint32_t main_load_va;\n\
         \x20   uint32_t drv_load_va;\n\
         \x20   uint32_t digadiag_raw_bytes;\n\
         \x20   uint16_t main_build_count;\n\
         \x20   uint32_t bgo_uncached_base_va;\n\
         \x20   uint16_t bgo_sector_count;\n\
         \x20   uint16_t bgo_first_physical_sa;\n\
         \x20   uint32_t eemul_uncached_base_va;\n\
         \x20   uint8_t bgo_flags;\n\
         }} digaos_train_entry_t;\n\n\
         typedef struct digaos_model_entry_s {{\n\
         \x20   const char *model_id;\n\
         \x20   const char *series;\n\
         \x20   const char *region_suffix;\n\
         \x20   const char *hw_code;\n\
         \x20   uint16_t board_idx;\n\
         \x20   uint16_t train_idx;\n\
         \x20   uint16_t nor_layout_idx;\n\
         \x20   uint8_t board_tier;\n\
         \x20   uint8_t train_tier;\n\
         }} digaos_model_entry_t;\n\n\
         extern const digaos_soc_entry_t k_digaos_ssot_socs[DIGAOS_SSOT_SOC_COUNT];\n\
         extern const digaos_nor_layout_entry_t k_digaos_ssot_nor_layouts[DIGAOS_SSOT_NOR_LAYOUT_COUNT];\n\
         extern const digaos_board_entry_t k_digaos_ssot_boards[DIGAOS_SSOT_BOARD_COUNT];\n\
         extern const digaos_train_entry_t k_digaos_ssot_trains[DIGAOS_SSOT_TRAIN_COUNT];\n\
         extern const digaos_model_entry_t k_digaos_ssot_models[DIGAOS_SSOT_MODEL_COUNT];\n",
        snap.socs.len(),
        snap.nor_layouts.len(),
        snap.boards.len(),
        snap.trains.len(),
        snap.models.len(),
    );
}

/// Appends multi-device `.rodata` arrays to `digaos_ssot_tables.c`.
pub(super) fn append_device_catalog_tables(out: &mut String) {
    let snap = collect_device_catalog();

    out.push_str("\nconst digaos_soc_entry_t k_digaos_ssot_socs[DIGAOS_SSOT_SOC_COUNT] = {\n");
    for s in &snap.socs {
        let _ = writeln!(
            out,
            "    {{ \"{}\", \"{}\", \"{}\", 0x{:08X}UL, {}UL, {}u }},",
            c_escaped(&s.id),
            c_escaped(&s.part_number),
            c_escaped(&s.core_ref),
            s.lethal_mmio0_u32,
            s.uart_baud,
            u8::from(s.nsw5v_hiz_only),
        );
    }
    out.push_str(
        "};\n\nconst digaos_nor_layout_entry_t k_digaos_ssot_nor_layouts[DIGAOS_SSOT_NOR_LAYOUT_COUNT] = {\n",
    );
    for l in &snap.nor_layouts {
        let _ = writeln!(
            out,
            "    {{ \"{}\", \"{}\", 0x{:08X}UL, 0x{:08X}UL, 0x{:08X}UL, {}u, 0x{:08X}UL, {}u, {}u }},",
            c_escaped(&l.id),
            c_escaped(&l.train_ref),
            l.flash_bytes,
            l.ipl_end_u32,
            l.bgo_start_u32,
            l.bgo_sector_count,
            l.nvram_start_u32,
            u8::from(l.has_main_xip),
            u8::from(l.has_eemul),
        );
    }
    out.push_str(
        "};\n\nconst digaos_board_entry_t k_digaos_ssot_boards[DIGAOS_SSOT_BOARD_COUNT] = {\n",
    );
    for b in &snap.boards {
        let _ = writeln!(
            out,
            "    {{ \"{}\", \"{}\", \"{}\", 0x{:08X}UL, {}u, {}u, {}u }},",
            c_escaped(&b.id),
            c_escaped(&b.pcb_code),
            c_escaped(&b.soc_id),
            b.flash_bytes,
            u8::from(b.p7501_present),
            u8::from(b.has_hdd),
            u8::from(b.has_sd),
        );
    }
    out.push_str(
        "};\n\nconst digaos_train_entry_t k_digaos_ssot_trains[DIGAOS_SSOT_TRAIN_COUNT] = {\n",
    );
    for t in &snap.trains {
        let _ = writeln!(
            out,
            "    {{ \"{}\", \"{}\", \"{}\", 0x{:08X}UL, 0x{:08X}UL, 0x{:08X}UL, {}UL, {}u, 0x{:08X}UL, {}u, {}u, 0x{:08X}UL, 0x{:02X}u }},",
            c_escaped(&t.id),
            c_escaped(&t.soc_core_id),
            c_escaped(&t.loader_version),
            t.prog_load_va_u32,
            t.main_load_va_u32,
            t.drv_load_va_u32,
            t.digadiag_raw_bytes,
            t.main_build_count,
            t.bgo_uncached_base_va_u32,
            t.bgo_sector_count,
            t.bgo_first_physical_sa,
            t.eemul_uncached_base_va_u32,
            t.bgo_flags,
        );
    }
    out.push_str(
        "};\n\nconst digaos_model_entry_t k_digaos_ssot_models[DIGAOS_SSOT_MODEL_COUNT] = {\n",
    );
    for m in &snap.models {
        let _ = writeln!(
            out,
            "    {{ \"{}\", \"{}\", \"{}\", \"{}\", {}u, {}u, {}u, {}u, {}u }},",
            c_escaped(&m.model_id),
            c_escaped(&m.series),
            c_escaped(&m.region_suffix),
            c_escaped(&m.hw_code),
            m.board_idx,
            m.train_idx,
            m.nor_layout_idx,
            m.board_tier,
            m.train_tier,
        );
    }
    out.push_str("};\n");
}

/// Builds the TypeScript device catalog literal string appended to `apps/desktop/src/models/generated/digaos.ts`.
pub(super) fn render_ts_device_catalog_section() -> String {
    let snap = collect_device_catalog();
    let cat_json =
        serde_json::to_string_pretty(&snap).expect("DigaOS device catalog must serialize cleanly");
    format!(
        "\nexport interface DigaOsSocCatalogEntry {{\n\
         \x20 readonly id: string;\n\
         \x20 readonly part_number: string;\n\
         \x20 readonly core_ref: string;\n\
         \x20 readonly lethal_mmio0: string;\n\
         \x20 readonly uart_baud: number;\n\
         \x20 readonly nsw5v_hiz_only: boolean;\n\
         }}\n\n\
         export interface DigaOsNorLayoutCatalogEntry {{\n\
         \x20 readonly id: string;\n\
         \x20 readonly train_ref: string;\n\
         \x20 readonly flash_bytes: number;\n\
         \x20 readonly ipl_end_off: string;\n\
         \x20 readonly bgo_start_off: string;\n\
         \x20 readonly bgo_sector_count: number;\n\
         \x20 readonly nvram_start_off: string;\n\
         \x20 readonly has_main_xip: boolean;\n\
         \x20 readonly has_eemul: boolean;\n\
         }}\n\n\
         export interface DigaOsBoardCatalogEntry {{\n\
         \x20 readonly id: string;\n\
         \x20 readonly pcb_code: string;\n\
         \x20 readonly soc_id: string;\n\
         \x20 readonly flash_bytes: number;\n\
         \x20 readonly p7501_present: boolean;\n\
         \x20 readonly has_hdd: boolean;\n\
         \x20 readonly has_sd: boolean;\n\
         }}\n\n\
         export interface DigaOsTrainCatalogEntry {{\n\
         \x20 readonly id: string;\n\
         \x20 readonly soc_core_id: string;\n\
         \x20 readonly loader_version: string;\n\
         \x20 readonly prog_load_va: string;\n\
         \x20 readonly main_load_va: string;\n\
         \x20 readonly drv_load_va: string;\n\
         \x20 readonly digadiag_raw_bytes: number;\n\
         \x20 readonly main_build_count: number;\n\
         \x20 readonly bgo_uncached_base_va: string;\n\
         \x20 readonly bgo_sector_count: number;\n\
         \x20 readonly bgo_first_physical_sa: number;\n\
         \x20 readonly eemul_uncached_base_va: string;\n\
         \x20 readonly bgo_flags: number;\n\
         }}\n\n\
         export interface DigaOsModelCatalogEntry {{\n\
         \x20 readonly model_id: string;\n\
         \x20 readonly series: string;\n\
         \x20 readonly region_suffix: string;\n\
         \x20 readonly hw_code: string;\n\
         \x20 readonly board_idx: number;\n\
         \x20 readonly train_idx: number;\n\
         \x20 readonly nor_layout_idx: number;\n\
         \x20 readonly board_tier: number;\n\
         \x20 readonly train_tier: number;\n\
         }}\n\n\
         export interface DigaOsDeviceCatalog {{\n\
         \x20 readonly socs: readonly DigaOsSocCatalogEntry[];\n\
         \x20 readonly nor_layouts: readonly DigaOsNorLayoutCatalogEntry[];\n\
         \x20 readonly boards: readonly DigaOsBoardCatalogEntry[];\n\
         \x20 readonly trains: readonly DigaOsTrainCatalogEntry[];\n\
         \x20 readonly models: readonly DigaOsModelCatalogEntry[];\n\
         }}\n\n\
         export const DIGAOS_DEVICE_CATALOG: DigaOsDeviceCatalog = {cat_json};\n"
    )
}
