#![deny(unsafe_code)]

//! C11 header (`digaos_ssot.h`) peripheral definitions (AIOF, AVDD, IIC, SDCD, DAVIS, MEIHFS) and struct declarations.

use std::fmt::Write as _;

use crate::constants::{
    AIOF_CONT_OFF, AIOF_CONT_SETUP_0IRE_LIGHTER, AIOF_CONT_SETUP_75IRE_DARKER,
    AIOF_FS0_NON_STANDARD, AIOF_FS0_OFF, AIOF_FS0_STANDARD, AIOF_V_CLOCK_START, AIOF_V_OFF,
    AIOF_VMODESEL_NTSC, AIOF_VMODESEL_OFF, AIOF_VMODESEL_PAL, AIOF_VMODESEL_PAL_M,
    AIOF_YC3_MVAGC_LINE_TBC_BIT, AIOF_YC3_OFF, AM34_AIOF_BASE, AM34_AVDD_BASE, AM34_IIC0_BASE,
    AM34_IIC1_BASE, AM34_SDCD_BUS_CFG_VA, AM34_SDCD_MMIO_BASE, AVDD_DACOUT1_OFF, AVDD_NPALCTL0_OFF,
    AVDD_REC656IN_OFF, AVDD_VDECCTL1_OFF, AVDD_VOUTMODE0_OFF, IC3001_I2C_ADDR_8BIT_WRITE,
    LBA_JOURNAL_CATALOG_OFFSET, LBA_MIRROR_MBR_SECTOR, LBA_PARTITION_1_SECTOR,
    LBA_SECTOR_SIZE_BYTES,
};
use crate::hdd::capacity_patch::specs::DYNAMIC_UNCLAMPED_MAX_BLOCKS_2KB;
use crate::re::davis_probe::{
    DAVIS_CH0_CONTROL_REG_VA, DAVIS_CH1_CONTROL_REG_VA, DAVIS_CH1_RESET_REG_VA,
};

use super::DigaOsConfigSpec;
use super::header_decls::*;
use super::header_gen::{push_def_u8, push_def_u16, push_def_u32};
use crate::ssot::registry::HardwareProfileRegistry;

pub(super) fn append_peripherals_storage_and_tables(out: &mut String, cfg: &DigaOsConfigSpec) {
    push_def_u32(out, "DIGAOS_SSOT_AIOF_BASE", AM34_AIOF_BASE, true);
    push_def_u32(
        out,
        "DIGAOS_SSOT_AIOF_VMODESEL_OFF",
        AIOF_VMODESEL_OFF,
        true,
    );
    push_def_u32(out, "DIGAOS_SSOT_AIOF_FS0_OFF", AIOF_FS0_OFF, true);
    push_def_u16(out, "DIGAOS_SSOT_AIOF_FS0_STD", AIOF_FS0_STANDARD);
    push_def_u16(out, "DIGAOS_SSOT_AIOF_FS0_NONSTD", AIOF_FS0_NON_STANDARD);
    push_def_u32(out, "DIGAOS_SSOT_AIOF_YC3_OFF", AIOF_YC3_OFF, true);
    push_def_u16(
        out,
        "DIGAOS_SSOT_AIOF_YC3_MVAGC",
        AIOF_YC3_MVAGC_LINE_TBC_BIT,
    );
    push_def_u32(out, "DIGAOS_SSOT_AIOF_V_OFF", AIOF_V_OFF, true);
    push_def_u16(out, "DIGAOS_SSOT_AIOF_V_ENABLE", AIOF_V_CLOCK_START);
    push_def_u32(out, "DIGAOS_SSOT_AIOF_CONT_OFF", AIOF_CONT_OFF, true);
    push_def_u16(
        out,
        "DIGAOS_SSOT_AIOF_CONT_0IRE",
        AIOF_CONT_SETUP_0IRE_LIGHTER,
    );
    push_def_u16(
        out,
        "DIGAOS_SSOT_AIOF_CONT_75IRE",
        AIOF_CONT_SETUP_75IRE_DARKER,
    );
    push_def_u16(out, "DIGAOS_SSOT_VMODESEL_NTSC", AIOF_VMODESEL_NTSC);
    push_def_u16(out, "DIGAOS_SSOT_VMODESEL_PAL_M", AIOF_VMODESEL_PAL_M);
    push_def_u16(out, "DIGAOS_SSOT_VMODESEL_PAL", AIOF_VMODESEL_PAL);
    push_def_u32(
        out,
        "DIGAOS_SSOT_XTAL_NTSC_M_HZ",
        DIGAOS_XTAL_NTSC_M_HZ,
        false,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_XTAL_PAL_M_HZ",
        DIGAOS_XTAL_PAL_M_HZ,
        false,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_P7501_NSW5V_UPSTREAM_MV",
        DIGAOS_P7501_NSW5V_UPSTREAM_MV,
        false,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_P7501_NSW5V_MEASURED_MV",
        DIGAOS_P7501_NSW5V_MEASURED_MV,
        false,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_AIOF_REC656_OFF",
        DIGAOS_AIOF_REC656_OFF,
        true,
    );
    push_def_u16(out, "DIGAOS_SSOT_AIOF_REC656_NTSC", DIGAOS_AIOF_REC656_NTSC);
    push_def_u32(
        out,
        "DIGAOS_SSOT_AIOF_COMMON_OFF",
        DIGAOS_AIOF_COMMON_OFF,
        true,
    );
    push_def_u16(out, "DIGAOS_SSOT_AIOF_COMMON_525", DIGAOS_AIOF_COMMON_525);
    push_def_u32(out, "DIGAOS_SSOT_AIOF_SYNC_OFF", DIGAOS_AIOF_SYNC_OFF, true);
    push_def_u16(out, "DIGAOS_SSOT_AIOF_SYNC_525", DIGAOS_AIOF_SYNC_525);

    push_def_u32(out, "DIGAOS_SSOT_AVDD_BASE", AM34_AVDD_BASE, true);
    push_def_u32(out, "DIGAOS_SSOT_AVDD_DACOUT1_OFF", AVDD_DACOUT1_OFF, true);
    push_def_u32(
        out,
        "DIGAOS_SSOT_AVDD_VOUTMODE0_OFF",
        AVDD_VOUTMODE0_OFF,
        true,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_AVDD_REC656IN_OFF",
        AVDD_REC656IN_OFF,
        true,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_AVDD_NPALCTL0_OFF",
        AVDD_NPALCTL0_OFF,
        true,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_AVDD_VDECCTL1_OFF",
        AVDD_VDECCTL1_OFF,
        true,
    );
    push_def_u32(out, "DIGAOS_SSOT_AVDD_CLK_OFF", DIGAOS_AVDD_CLK_OFF, true);
    let _ = writeln!(out, "#define DIGAOS_SSOT_AVDD_CLK_READ_ONLY 1U");
    push_def_u16(out, "DIGAOS_SSOT_AVDD_CLK_480I", DIGAOS_AVDD_CLK_480I);
    push_def_u32(
        out,
        "DIGAOS_SSOT_AVDD_ACTIVE_SIZE_480I",
        DIGAOS_AVDD_ACTIVE_SIZE_480I,
        true,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_AVDD_SYNC_480I",
        DIGAOS_AVDD_SYNC_480I,
        true,
    );
    push_def_u16(out, "DIGAOS_SSOT_AVDD_CLK_576I", DIGAOS_AVDD_CLK_576I);
    push_def_u32(
        out,
        "DIGAOS_SSOT_AVDD_ACTIVE_SIZE_576I",
        DIGAOS_AVDD_ACTIVE_SIZE_576I,
        true,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_AVDD_SYNC_576I",
        DIGAOS_AVDD_SYNC_576I,
        true,
    );
    push_def_u16(
        out,
        "DIGAOS_SSOT_AVDD_DACOUT1_UNMUTED",
        DIGAOS_AVDD_DACOUT1_UNMUTED,
    );
    push_def_u16(
        out,
        "DIGAOS_SSOT_AVDD_DACOUT1_MUTED",
        DIGAOS_AVDD_DACOUT1_MUTED,
    );
    push_def_u16(
        out,
        "DIGAOS_SSOT_AVDD_DACOUT1_MUTE_BIT",
        DIGAOS_AVDD_DACOUT1_MUTE_BIT,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_AVDD_NPALCTL0_HI_KEEP",
        DIGAOS_AVDD_NPALCTL0_HI_KEEP,
        true,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_MAIN3410_CONFIG1_RAM",
        DIGAOS_MAIN3410_CONFIG1_RAM,
        true,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_MAIN3410_CFG_PON_REBOOT_VA",
        DIGAOS_MAIN3410_CFG_PON_REBOOT_VA,
        true,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_MAIN3410_CFG_U88_CODE_VA",
        DIGAOS_MAIN3410_CFG_U88_CODE_VA,
        true,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_MAIN3410_CFG_TV_SYS_VA",
        DIGAOS_MAIN3410_CFG_TV_SYS_VA,
        true,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_MAIN3410_AVOUT_TV_SYS_VA",
        DIGAOS_MAIN3410_AVOUT_TV_SYS_VA,
        true,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_MAIN3410_SYS_POW_STATE_VA",
        DIGAOS_MAIN3410_SYS_POW_STATE_VA,
        true,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_MAIN3410_MARKET_CODE_VA",
        DIGAOS_MAIN3410_MARKET_CODE_VA,
        true,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_PROG061_AUTOBOOT_STAMP_VA",
        DIGAOS_PROG061_AUTOBOOT_STAMP_VA,
        true,
    );
    push_def_u8(
        out,
        "DIGAOS_SSOT_WAKEUP_XRESET_INVALID",
        DIGAOS_WAKEUP_XRESET_INVALID,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_STAGE15_NOR_BYTES",
        DIGAOS_STAGE15_NOR_BYTES,
        true,
    );

    push_def_u32(out, "DIGAOS_SSOT_IIC0_BASE", AM34_IIC0_BASE, true);
    push_def_u32(out, "DIGAOS_SSOT_IIC1_BASE", AM34_IIC1_BASE, true);
    push_def_u8(
        out,
        "DIGAOS_SSOT_IC3001_EC_ADDR8",
        IC3001_I2C_ADDR_8BIT_WRITE,
    );
    push_def_u32(out, "DIGAOS_SSOT_SDCD_BASE", AM34_SDCD_MMIO_BASE, true);
    push_def_u32(out, "DIGAOS_SSOT_SDCD_BUS_CFG", AM34_SDCD_BUS_CFG_VA, true);

    push_def_u32(
        out,
        "DIGAOS_SSOT_DAVIS_CH0_BASE",
        DIGAOS_DAVIS_CH0_BASE_ADDR,
        true,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_DAVIS_CH0_RST",
        DAVIS_CH0_CONTROL_REG_VA,
        true,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_DAVIS_CH1_BASE",
        DAVIS_CH1_CONTROL_REG_VA,
        true,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_DAVIS_CH1_RST",
        DAVIS_CH1_RESET_REG_VA,
        true,
    );
    let wait_ms = DIGAOS_SATA_BRIDGE_WAIT_MS;
    let _ = writeln!(
        out,
        "#define {:<38} {wait_ms}U",
        "DIGAOS_SSOT_SATA_BRIDGE_WAIT_MS"
    );
    for (name, val) in [
        (
            "DIGAOS_SSOT_SATA_BRIDGE_WAIT_FAST_MS",
            DIGAOS_SATA_BRIDGE_WAIT_FAST_MS,
        ),
        (
            "DIGAOS_SSOT_SATA_BRIDGE_WAIT_SAFE_MS",
            DIGAOS_SATA_BRIDGE_WAIT_SAFE_MS,
        ),
        (
            "DIGAOS_SSOT_SATA_BRIDGE_WAIT_COMPAT_MS",
            DIGAOS_SATA_BRIDGE_WAIT_COMPAT_MS,
        ),
    ] {
        let _ = writeln!(out, "#define {name:<38} {val}U");
    }
    let eh55lb_main_adler32 = HardwareProfileRegistry::builtin()
        .bundle()
        .firmware_trains
        .get("loader_ver061_toc48_main57")
        .and_then(|t| t.main_builds.iter().find(|b| b.build_id == "3050UP"))
        .and_then(|b| b.patched_adler32_stride16)
        .expect("SSOT loader_ver061_toc48_main57 3050UP patched_adler32_stride16 required");
    for (name, val) in [
        ("DIGAOS_SSOT_NOR_SBOX_OFF", DIGAOS_NOR_SBOX_OFF),
        ("DIGAOS_SSOT_NOR_KEY_MAT_OFF", DIGAOS_NOR_KEY_MAT_OFF),
        ("DIGAOS_SSOT_NOR_SATA_PATCH_OFF", DIGAOS_NOR_SATA_PATCH_OFF),
        ("DIGAOS_SSOT_EH55LB_MAIN_ADLER32", eh55lb_main_adler32),
        ("DIGAOS_SSOT_AVDD_INTMASK0_OFF", DIGAOS_AVDD_INTMASK0_OFF),
        ("DIGAOS_SSOT_AVDD_INTMASK1_OFF", DIGAOS_AVDD_INTMASK1_OFF),
        (
            "DIGAOS_SSOT_AVDD_REAL_DACOUT1_OFF",
            DIGAOS_AVDD_REAL_DACOUT1_OFF,
        ),
        (
            "DIGAOS_SSOT_AVDD_REAL_DACOUT2_OFF",
            DIGAOS_AVDD_REAL_DACOUT2_OFF,
        ),
        (
            "DIGAOS_SSOT_AVDD_REAL_DACOUT3_OFF",
            DIGAOS_AVDD_REAL_DACOUT3_OFF,
        ),
        (
            "DIGAOS_SSOT_AVDD_REAL_DACOUT4_OFF",
            DIGAOS_AVDD_REAL_DACOUT4_OFF,
        ),
        (
            "DIGAOS_SSOT_AVDD_REAL_DACOUT5_OFF",
            DIGAOS_AVDD_REAL_DACOUT5_OFF,
        ),
        (
            "DIGAOS_SSOT_AVDD_REAL_VOUTMODE0_OFF",
            DIGAOS_AVDD_REAL_VOUTMODE0_OFF,
        ),
        (
            "DIGAOS_SSOT_AVDD_REAL_VOUTMODE2_OFF",
            DIGAOS_AVDD_REAL_VOUTMODE2_OFF,
        ),
        (
            "DIGAOS_SSOT_AVDD_REAL_VOUTMODE5_OFF",
            DIGAOS_AVDD_REAL_VOUTMODE5_OFF,
        ),
        (
            "DIGAOS_SSOT_AVDD_REAL_BURSTLEV_OFF",
            DIGAOS_AVDD_REAL_BURSTLEV_OFF,
        ),
    ] {
        push_def_u32(out, name, val, true);
    }

    push_def_u32(
        out,
        "DIGAOS_SSOT_SECTOR_BYTES",
        const {
            assert!((LBA_SECTOR_SIZE_BYTES as u64) <= u32::MAX as u64);
            LBA_SECTOR_SIZE_BYTES as u32
        },
        false,
    );
    push_def_u32(out, "DIGAOS_SSOT_MEIHFS_MBR_LBA", 0, false);
    push_def_u32(
        out,
        "DIGAOS_SSOT_MEIHFS_JOURNAL_LBA",
        const {
            let v = LBA_JOURNAL_CATALOG_OFFSET / LBA_SECTOR_SIZE_BYTES as u64;
            assert!(v <= u32::MAX as u64);
            v as u32
        },
        false,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_MEIHFS_MBR_MIRROR_LBA",
        const {
            assert!(LBA_MIRROR_MBR_SECTOR <= u32::MAX as u64);
            LBA_MIRROR_MBR_SECTOR as u32
        },
        false,
    );
    let pri_fw = const {
        assert!(LBA_PARTITION_1_SECTOR <= u32::MAX as u64);
        LBA_PARTITION_1_SECTOR as u32
    };
    push_def_u32(out, "DIGAOS_SSOT_MEIHFS_PRIMARY_FW_LBA", pri_fw, true);
    push_def_u32(out, "DIGAOS_SSOT_MEIHFS_MIRROR_DELTA_LBA", pri_fw * 2, true);
    push_def_u32(
        out,
        "DIGAOS_SSOT_MEIHFS_MIN_DISK_LBA",
        DIGAOS_MIN_DISK_LBA_5GB,
        true,
    );
    push_def_u32(
        out,
        "DIGAOS_SSOT_MEIHFS_MAX_BLOCKS_2KB",
        DYNAMIC_UNCLAMPED_MAX_BLOCKS_2KB,
        true,
    );

    super::header_decls::append_c11_menu_theme_power_decls(out, cfg);
}
