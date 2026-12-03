#![deny(unsafe_code)]

//! C11 header (`digaos_ssot.h`) constant definitions and struct/extern declarations.

use std::fmt::Write as _;

use crate::constants::{
    AVDD_ACTIVE_SIZE_480I, AVDD_ACTIVE_SIZE_576I, AVDD_BURSTLEV_OFF, AVDD_CLK_480I, AVDD_CLK_576I,
    AVDD_CLK_OFF, AVDD_DACOUT1_MUTE_BIT, AVDD_DACOUT1_MUTED, AVDD_DACOUT1_OFF,
    AVDD_DACOUT1_UNMUTED, AVDD_DACOUT2_OFF, AVDD_DACOUT3_OFF, AVDD_DACOUT4_OFF, AVDD_DACOUT5_OFF,
    AVDD_INTMASK0_OFF, AVDD_INTMASK1_OFF, AVDD_NPALCTL0_PRESERVED_HI_WORD, AVDD_SYNC_480I,
    AVDD_SYNC_576I, AVDD_VOUTMODE0_OFF, AVDD_VOUTMODE2_OFF, AVDD_VOUTMODE5_OFF,
    P7501_NSW5V_MEASURED_MV, P7501_NSW5V_UPSTREAM_MV,
};

use super::DigaOsConfigSpec;

pub(super) const DIGAOS_DAVIS_CH0_BASE_ADDR: u32 = 0x8900_0400;
pub(super) const DIGAOS_MIN_DISK_LBA_5GB: u32 = 0x0093_0E20;
pub(super) const DIGAOS_SATA_BRIDGE_WAIT_MS: u32 = 300;
pub(super) const DIGAOS_SATA_BRIDGE_WAIT_FAST_MS: u32 = 200;
pub(super) const DIGAOS_SATA_BRIDGE_WAIT_SAFE_MS: u32 = 500;
pub(super) const DIGAOS_SATA_BRIDGE_WAIT_COMPAT_MS: u32 = 1_000;
pub(super) const DIGAOS_NOR_SBOX_OFF: u32 = 0x0003_2580;
pub(super) const DIGAOS_NOR_KEY_MAT_OFF: u32 = 0x0003_55A8;
pub(super) const DIGAOS_NOR_SATA_PATCH_OFF: u32 = 0x0001_AA40;
pub(super) const DIGAOS_AVDD_INTMASK0_OFF: u32 = AVDD_INTMASK0_OFF;
pub(super) const DIGAOS_AVDD_INTMASK1_OFF: u32 = AVDD_INTMASK1_OFF;
pub(super) const DIGAOS_AVDD_REAL_DACOUT1_OFF: u32 = AVDD_DACOUT1_OFF;
pub(super) const DIGAOS_AVDD_REAL_DACOUT2_OFF: u32 = AVDD_DACOUT2_OFF;
pub(super) const DIGAOS_AVDD_REAL_DACOUT3_OFF: u32 = AVDD_DACOUT3_OFF;
pub(super) const DIGAOS_AVDD_REAL_DACOUT4_OFF: u32 = AVDD_DACOUT4_OFF;
pub(super) const DIGAOS_AVDD_REAL_DACOUT5_OFF: u32 = AVDD_DACOUT5_OFF;
pub(super) const DIGAOS_AVDD_REAL_VOUTMODE0_OFF: u32 = AVDD_VOUTMODE0_OFF;
pub(super) const DIGAOS_AVDD_REAL_VOUTMODE2_OFF: u32 = AVDD_VOUTMODE2_OFF;
pub(super) const DIGAOS_AVDD_REAL_VOUTMODE5_OFF: u32 = AVDD_VOUTMODE5_OFF;
pub(super) const DIGAOS_AVDD_REAL_BURSTLEV_OFF: u32 = AVDD_BURSTLEV_OFF;
pub(super) const DIGAOS_XTAL_NTSC_M_HZ: u32 = 3_579_545;
pub(super) const DIGAOS_XTAL_PAL_M_HZ: u32 = 3_575_611;
pub(super) const DIGAOS_P7501_NSW5V_UPSTREAM_MV: u32 = P7501_NSW5V_UPSTREAM_MV;
pub(super) const DIGAOS_P7501_NSW5V_MEASURED_MV: u32 = P7501_NSW5V_MEASURED_MV;
pub(super) const DIGAOS_AIOF_REC656_OFF: u32 = 0x0004;
pub(super) const DIGAOS_AIOF_REC656_NTSC: u16 = 0x0C00;
pub(super) const DIGAOS_AIOF_COMMON_OFF: u32 = 0x0008;
pub(super) const DIGAOS_AIOF_COMMON_525: u16 = 0x3C50;
pub(super) const DIGAOS_AIOF_SYNC_OFF: u32 = 0x000C;
pub(super) const DIGAOS_AIOF_SYNC_525: u16 = 0x057C;
pub(super) const DIGAOS_AVDD_CLK_OFF: u32 = AVDD_CLK_OFF;
pub(super) const DIGAOS_AVDD_CLK_480I: u16 = AVDD_CLK_480I;
pub(super) const DIGAOS_AVDD_ACTIVE_SIZE_480I: u32 = AVDD_ACTIVE_SIZE_480I;
pub(super) const DIGAOS_AVDD_SYNC_480I: u32 = AVDD_SYNC_480I;
pub(super) const DIGAOS_AVDD_CLK_576I: u16 = AVDD_CLK_576I;
pub(super) const DIGAOS_AVDD_ACTIVE_SIZE_576I: u32 = AVDD_ACTIVE_SIZE_576I;
pub(super) const DIGAOS_AVDD_SYNC_576I: u32 = AVDD_SYNC_576I;
pub(super) const DIGAOS_AVDD_DACOUT1_UNMUTED: u16 = AVDD_DACOUT1_UNMUTED;
pub(super) const DIGAOS_AVDD_DACOUT1_MUTED: u16 = AVDD_DACOUT1_MUTED;
pub(super) const DIGAOS_AVDD_DACOUT1_MUTE_BIT: u16 = AVDD_DACOUT1_MUTE_BIT;
pub(super) const DIGAOS_AVDD_NPALCTL0_HI_KEEP: u32 = AVDD_NPALCTL0_PRESERVED_HI_WORD;
pub(super) const DIGAOS_MAIN3410_CONFIG1_RAM: u32 = 0x5318_4B44;
pub(super) const DIGAOS_MAIN3410_CFG_PON_REBOOT_VA: u32 = 0x5318_4C04;
pub(super) const DIGAOS_MAIN3410_CFG_U88_CODE_VA: u32 = 0x5318_59A8;
pub(super) const DIGAOS_MAIN3410_CFG_TV_SYS_VA: u32 = 0x5318_5E30;
pub(super) const DIGAOS_MAIN3410_AVOUT_TV_SYS_VA: u32 = 0x515C_D08C;
pub(super) const DIGAOS_MAIN3410_SYS_POW_STATE_VA: u32 = 0x515C_D4E0;
pub(super) const DIGAOS_MAIN3410_MARKET_CODE_VA: u32 = 0x5318_6DBC;
pub(super) const DIGAOS_PROG061_AUTOBOOT_STAMP_VA: u32 = 0x5043_95FC;
pub(super) const DIGAOS_WAKEUP_XRESET_INVALID: u8 = 0x70;
pub(super) const DIGAOS_STAGE15_NOR_BYTES: u32 = 0x0004_0000;

pub(super) fn append_c11_menu_theme_power_decls(out: &mut String, cfg: &DigaOsConfigSpec) {
    let total_menu_items: usize = cfg.menus.iter().map(|m| m.items.len()).sum();
    let _ = writeln!(
        out,
        "\n#define DIGAOS_SSOT_MENU_ITEM_COUNT     {}u\n\
         #define DIGAOS_SSOT_MENU_COUNT          {}u\n\
         #define DIGAOS_SSOT_THEME_COUNT         {}u\n\
         #define DIGAOS_SSOT_POWER_PROFILE_COUNT {}u\n\
         #define DIGAOS_SSOT_SOC_TARGET_COUNT    {}u\n\n\
         typedef struct digaos_menu_item_s {{\n\
         \x20   const char *id;\n\
         \x20   const char *label_key;\n\
         \x20   const char *command;\n\
         \x20   uint8_t kind;\n\
         \x20   uint8_t min_safety_tier;\n\
         \x20   uint8_t requires_unlock;\n\
         }} digaos_menu_item_t;\n\n\
         typedef struct digaos_menu_s {{\n\
         \x20   const char *id;\n\
         \x20   const char *title_key;\n\
         \x20   uint16_t item_start;\n\
         \x20   uint16_t item_count;\n\
         }} digaos_menu_t;\n\n\
         typedef struct digaos_theme_s {{\n\
         \x20   const char *id;\n\
         \x20   const char *name_key;\n\
         \x20   uint16_t bg_rgb565;\n\
         \x20   uint16_t fg_rgb565;\n\
         \x20   uint16_t accent_rgb565;\n\
         \x20   uint16_t warn_rgb565;\n\
         \x20   uint16_t danger_rgb565;\n\
         \x20   uint8_t osd_font_mode;\n\
         \x20   uint8_t overscan_px;\n\
         \x20   uint8_t contrast_level;\n\
         }} digaos_theme_t;\n\n\
         typedef struct digaos_power_profile_s {{\n\
         \x20   const char *id;\n\
         \x20   const char *name_key;\n\
         \x20   const char *soc_core_id;\n\
         \x20   uint8_t tbc_mode;\n\
         \x20   uint8_t aiof_fs0_mode;\n\
         \x20   uint8_t avdd_gain_preset;\n\
         \x20   uint8_t sata_udma_mode;\n\
         \x20   uint8_t dram_refresh_preset;\n\
         \x20   uint32_t uart_baud;\n\
         \x20   uint8_t unlock_required;\n\
         \x20   uint8_t lethal_mmio_guard;\n\
         \x20   uint8_t ipl_ro_guard;\n\
         }} digaos_power_profile_t;\n\n\
         typedef struct digaos_soc_target_s {{\n\
         \x20   const char *soc_core_id;\n\
         \x20   const char *soc_id;\n\
         \x20   const char *isa;\n\
         \x20   uint8_t is_big_endian;\n\
         \x20   uint8_t mmio_verified;\n\
         \x20   uint8_t is_primary_executable;\n\
         \x20   uint32_t logic_voltage_mv;\n\
         }} digaos_soc_target_t;\n\n\
         extern const digaos_menu_item_t k_digaos_ssot_menu_items[DIGAOS_SSOT_MENU_ITEM_COUNT];\n\
         extern const digaos_menu_t k_digaos_ssot_menus[DIGAOS_SSOT_MENU_COUNT];\n\
         extern const digaos_theme_t k_digaos_ssot_themes[DIGAOS_SSOT_THEME_COUNT];\n\
         extern const digaos_power_profile_t k_digaos_ssot_power_profiles[DIGAOS_SSOT_POWER_PROFILE_COUNT];\n\
         extern const digaos_soc_target_t k_digaos_ssot_soc_targets[DIGAOS_SSOT_SOC_TARGET_COUNT];\n",
        total_menu_items,
        cfg.menus.len(),
        cfg.themes.len(),
        cfg.power_profiles.len(),
        cfg.soc_targets.len(),
    );
    super::device_catalog_gen::append_device_catalog_header(out);
}
