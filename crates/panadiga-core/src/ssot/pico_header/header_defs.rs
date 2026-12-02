//! C11 `#define` blocks rendered for `firmware/picofw/generated/picofw_ssot.h`.

use crate::constants::{
    AM34_AIOF_BASE, AM34_AVDD_BASE, AM34_IC7501_TBUS_BASE, AM34_IIC0_BASE, AM34_IIC1_BASE,
    AM34_SDRAM_BASE, AM34_SDRAM_SIZE, AM34_SDRAM_STUB_RAW_ADDR, IC3001_I2C_ADDR_7BIT,
    LBA_PARTITION_1_SECTOR, PANA_DIGADIAG_DEFAULT_LOAD_ADDR, PANA_LZSS_WINDOW_INIT,
    PANA_LZSS_WINDOW_SIZE,
};
use crate::hdd::capacity_patch::specs::{
    DYNAMIC_UNCLAMPED_MAX_BLOCKS_2KB, OFF_CLAMP_BRANCH_OP, OFF_SLOT_200GB, OFF_SLOT_400GB,
    OFF_SLOT_FALLBACK, OPCODE_BLS, OPCODE_BRA, WIN_LEN,
};
use crate::re::davis_probe::{
    DAVIS_IDENTIFY_BUF_DEFAULT_VA, DAVIS_IDENTIFY_META_DEFAULT_VA, DAVIS_IDENTIFY_SENTINEL,
};
use crate::re::{
    NOR_AUTOBOOT_CAPSULE_HEADER_BYTES, NOR_AUTOBOOT_CAPSULE_MAGIC_LE,
    NOR_AUTOBOOT_CAPSULE_MAGIC_OFFSET,
};

use super::super::spec::constants::P7501_WDT_MAX_CMD_WINDOW_MS;
use super::header_gen::Eh55VerifiedNorContext;
use super::header_sections::write_padded_define;
use super::{
    P7501_AM34_LETHAL_REG_LEN_SSOT, P7501_AM34_LETHAL_REG2_ADDR_SSOT,
    P7501_AM34_LETHAL_REG2_LEN_SSOT, P7501_CLI_LINE_MAX_SSOT, P7501_FAST_STUB_PAGE_BYTES_SSOT,
    P7501_GDB_SECTOR_CACHE_SIZE_SSOT, P7501_GPIO_NSW5V_HIZ_GP3, P7501_GPIO_RX_GP2,
    P7501_GPIO_SW_UART_GP26, P7501_GPIO_TX_GP4, P7501_GPIO_XRESET_OD_GP5,
    P7501_IC3001_BR_NA_ADDR7_H_SSOT, P7501_IC3001_BR_NA_ADDR7_L_SSOT,
    P7501_JIG_DEFAULT_HOLD_MS_SSOT, P7501_MAX_FAST_WRITE_BYTES_SSOT, P7501_NSW5V_FUNCTION_SSOT,
    P7501_NSW5V_GPIO_MODE_SSOT, P7501_NSW5V_MEASURED_MV_SSOT, P7501_NSW5V_UPSTREAM_MV_SSOT,
    P7501_VDD_FLOATING_CEIL_MV, P7501_VDD_MIN_MV, P7501_VDD_NOMINAL_MV, P7501_VDD_PULLDOWN_MIN_MV,
    P7501_VDD_SAFE_MIN_MV, P7501_VDD_WAKE_MIN_MV, P7501_WDT_TIMEOUT_MS_SSOT,
};

pub(super) fn append_core_defs(out: &mut String, p7501_uart_baud: u32) {
    let core_defs: &[(&str, String)] = &[
        ("PICOFW_SSOT_DEFAULT_BAUD", format!("{p7501_uart_baud}UL")),
        ("PICOFW_SSOT_VDD_MIN_MV", format!("{P7501_VDD_MIN_MV}u")),
        (
            "PICOFW_SSOT_VDD_WAKE_MIN_MV",
            format!("{P7501_VDD_WAKE_MIN_MV}u"),
        ),
        (
            "PICOFW_SSOT_VDD_PULLDOWN_MIN_MV",
            format!("{P7501_VDD_PULLDOWN_MIN_MV}u"),
        ),
        (
            "PICOFW_SSOT_VDD_SAFE_MIN_MV",
            format!("{P7501_VDD_SAFE_MIN_MV}u"),
        ),
        (
            "PICOFW_SSOT_VDD_NOMINAL_MV",
            format!("{P7501_VDD_NOMINAL_MV}u"),
        ),
        (
            "PICOFW_SSOT_VDD_FLOATING_CEIL_MV",
            format!("{P7501_VDD_FLOATING_CEIL_MV}u"),
        ),
        (
            "PICOFW_SSOT_WDT_TIMEOUT_MS",
            format!("{P7501_WDT_TIMEOUT_MS_SSOT}u"),
        ),
        (
            "PICOFW_SSOT_WDT_MAX_CMD_WINDOW_MS",
            format!("{P7501_WDT_MAX_CMD_WINDOW_MS}u"),
        ),
        (
            "PICOFW_SSOT_CLI_LINE_MAX",
            format!("{P7501_CLI_LINE_MAX_SSOT}u"),
        ),
        (
            "PICOFW_SSOT_MAX_FAST_WRITE_BYTES",
            format!("{P7501_MAX_FAST_WRITE_BYTES_SSOT}u"),
        ),
        (
            "PICOFW_SSOT_FAST_STUB_PAGE_BYTES",
            format!("{P7501_FAST_STUB_PAGE_BYTES_SSOT}u"),
        ),
        (
            "PICOFW_SSOT_JIG_DEFAULT_HOLD_MS",
            format!("{P7501_JIG_DEFAULT_HOLD_MS_SSOT}u"),
        ),
        (
            "PICOFW_SSOT_GDB_SECTOR_CACHE_SIZE",
            format!("{P7501_GDB_SECTOR_CACHE_SIZE_SSOT}u\n"),
        ),
    ];
    for (name, val) in core_defs {
        write_padded_define(out, 35, name, val);
    }
}

pub(super) fn append_addr_defs(
    out: &mut String,
    ctx: &Eh55VerifiedNorContext,
    cs0_aperture_end: u32,
) {
    let ipl_l1_size = ctx.ipl_size;
    let ipl_l1_start = ctx.nor_cached_base;
    let ipl_l1_mirror_start = ctx.nor_uncached_base;
    let bgo_offset = ctx.bgo_offset;
    let bgo_size = ctx.bgo_size;

    let addr_defs: &[(&str, String)] = &[
        (
            "PICOFW_SSOT_IPL_LAYER1_START",
            format!("0x{ipl_l1_start:08X}UL"),
        ),
        (
            "PICOFW_SSOT_IPL_LAYER1_END",
            format!("0x{:08X}UL", ipl_l1_start + ipl_l1_size - 1),
        ),
        (
            "PICOFW_SSOT_IPL_LAYER1_MIRROR_START",
            format!("0x{ipl_l1_mirror_start:08X}UL"),
        ),
        (
            "PICOFW_SSOT_IPL_LAYER1_MIRROR_END",
            format!("0x{:08X}UL", ipl_l1_mirror_start + ipl_l1_size - 1),
        ),
        (
            "PICOFW_SSOT_IPL_LAYER1_SIZE",
            format!("0x{ipl_l1_size:08X}UL"),
        ),
        (
            "PICOFW_SSOT_CS0_CACHED_BASE",
            format!("0x{:08X}UL", ctx.nor_cached_base),
        ),
        (
            "PICOFW_SSOT_CS0_UNCACHED_BASE",
            format!("0x{ipl_l1_mirror_start:08X}UL"),
        ),
        (
            "PICOFW_SSOT_CS0_WINDOW_SIZE",
            format!("0x{:08X}UL", ctx.nor_cached_size),
        ),
        (
            "PICOFW_SSOT_CS0_APERTURE_END",
            format!("0x{cs0_aperture_end:08X}UL\n"),
        ),
        (
            "PICOFW_SSOT_SDRAM_CACHED_BASE",
            format!("0x{AM34_SDRAM_BASE:08X}UL"),
        ),
        (
            "PICOFW_SSOT_SDRAM_WINDOW_SIZE",
            format!("0x{AM34_SDRAM_SIZE:08X}UL"),
        ),
        (
            "PICOFW_SSOT_DIGADIAG_LOAD_ADDR",
            format!("0x{PANA_DIGADIAG_DEFAULT_LOAD_ADDR:08X}UL"),
        ),
        (
            "PICOFW_SSOT_SDRAM_STUB_RAW_ADDR",
            format!("0x{AM34_SDRAM_STUB_RAW_ADDR:08X}UL\n"),
        ),
        (
            "PICOFW_SSOT_AM34_LETHAL_REG_ADDR",
            format!("0x{:08X}UL", ctx.lethal_mmio0),
        ),
        (
            "PICOFW_SSOT_AM34_LETHAL_REG_LEN",
            format!("{P7501_AM34_LETHAL_REG_LEN_SSOT}UL"),
        ),
        (
            "PICOFW_SSOT_AM34_LETHAL_REG2_ADDR",
            format!("0x{P7501_AM34_LETHAL_REG2_ADDR_SSOT:08X}UL"),
        ),
        (
            "PICOFW_SSOT_AM34_LETHAL_REG2_LEN",
            format!("0x{P7501_AM34_LETHAL_REG2_LEN_SSOT:08X}UL"),
        ),
        (
            "PICOFW_SSOT_LZSS_WINDOW_SIZE",
            format!("0x{PANA_LZSS_WINDOW_SIZE:04X}u"),
        ),
        (
            "PICOFW_SSOT_LZSS_WINDOW_INIT",
            format!("0x{PANA_LZSS_WINDOW_INIT:04X}u"),
        ),
        (
            "PICOFW_SSOT_IC3001_BR_NA_ADDR7_L",
            format!("0x{P7501_IC3001_BR_NA_ADDR7_L_SSOT:02X}u"),
        ),
        (
            "PICOFW_SSOT_IC3001_BR_NA_ADDR7_H",
            format!("0x{P7501_IC3001_BR_NA_ADDR7_H_SSOT:02X}u"),
        ),
        (
            "PICOFW_SSOT_IC3001_EC_ADDR7",
            format!("0x{IC3001_I2C_ADDR_7BIT:02X}u"),
        ),
        ("PICOFW_SSOT_AIOF_BASE", format!("0x{AM34_AIOF_BASE:08X}UL")),
        ("PICOFW_SSOT_AVDD_BASE", format!("0x{AM34_AVDD_BASE:08X}UL")),
        ("PICOFW_SSOT_IIC0_BASE", format!("0x{AM34_IIC0_BASE:08X}UL")),
        ("PICOFW_SSOT_IIC1_BASE", format!("0x{AM34_IIC1_BASE:08X}UL")),
        (
            "PICOFW_SSOT_TBUS_BASE",
            format!("0x{AM34_IC7501_TBUS_BASE:08X}UL"),
        ),
        (
            "PICOFW_SSOT_AM34_SC0_CTR_ADDR",
            format!("0x{:08X}UL", ctx.sc0_uart_addr),
        ),
        (
            "PICOFW_SSOT_AM34_SDCD_BASE_ADDR",
            format!("0x{:08X}UL", ctx.sdcd_addr),
        ),
        (
            "PICOFW_SSOT_AM34_DAVIS_PRI_ADDR",
            format!("0x{:08X}UL", ctx.davis_pri_addr),
        ),
        (
            "PICOFW_SSOT_AM34_DAVIS_SEC_ADDR",
            format!("0x{:08X}UL\n", ctx.davis_sec_addr),
        ),
        ("PICOFW_SSOT_GPIO_RXD_GP2", format!("{P7501_GPIO_RX_GP2}u")),
        (
            "PICOFW_SSOT_GPIO_NSW5V_HIZ_GP3",
            format!("{P7501_GPIO_NSW5V_HIZ_GP3}u"),
        ),
        (
            "PICOFW_SSOT_NSW5V_UPSTREAM_MV",
            format!("{P7501_NSW5V_UPSTREAM_MV_SSOT}UL"),
        ),
        (
            "PICOFW_SSOT_NSW5V_MEASURED_MV",
            format!("{P7501_NSW5V_MEASURED_MV_SSOT}UL"),
        ),
        (
            "PICOFW_SSOT_NSW5V_GPIO_MODE",
            format!("\"{}\"", P7501_NSW5V_GPIO_MODE_SSOT),
        ),
        (
            "PICOFW_SSOT_NSW5V_FUNCTION",
            format!("\"{}\"", P7501_NSW5V_FUNCTION_SSOT),
        ),
        ("PICOFW_SSOT_GPIO_TXD_GP4", format!("{P7501_GPIO_TX_GP4}u")),
        (
            "PICOFW_SSOT_GPIO_XRESET_OD_GP5",
            format!("{P7501_GPIO_XRESET_OD_GP5}u"),
        ),
        (
            "PICOFW_SSOT_GPIO_SW_UART_GP26",
            format!("{P7501_GPIO_SW_UART_GP26}u\n"),
        ),
        ("PICOFW_SSOT_BGO_OFFSET", format!("0x{bgo_offset:08X}UL")),
        (
            "PICOFW_SSOT_BGO_HW_BASE",
            format!("0x{:08X}UL", ipl_l1_mirror_start + bgo_offset),
        ),
        ("PICOFW_SSOT_BGO_SIZE", format!("0x{bgo_size:08X}UL")),
        (
            "PICOFW_SSOT_BGO_SECTOR_COUNT",
            format!("{}u\n", ctx.bgo_sector_count),
        ),
        (
            "PICOFW_SSOT_NOR_AUTOBOOT_HDR_BYTES",
            format!("{NOR_AUTOBOOT_CAPSULE_HEADER_BYTES}u"),
        ),
        (
            "PICOFW_SSOT_NOR_AUTOBOOT_MAGIC_OFF",
            format!("0x{NOR_AUTOBOOT_CAPSULE_MAGIC_OFFSET:02X}u"),
        ),
        (
            "PICOFW_SSOT_NOR_AUTOBOOT_MAGIC_LE",
            format!("0x{NOR_AUTOBOOT_CAPSULE_MAGIC_LE:08X}UL\n"),
        ),
        ("PICOFW_SSOT_HDD_CLAMP_WIN_LEN", format!("0x{WIN_LEN:02X}u")),
        (
            "PICOFW_SSOT_HDD_CLAMP_OFF_400GB",
            format!("0x{OFF_SLOT_400GB:02X}u"),
        ),
        (
            "PICOFW_SSOT_HDD_CLAMP_OFF_200GB",
            format!("0x{OFF_SLOT_200GB:02X}u"),
        ),
        (
            "PICOFW_SSOT_HDD_CLAMP_OFF_FALLBACK",
            format!("0x{OFF_SLOT_FALLBACK:02X}u"),
        ),
        (
            "PICOFW_SSOT_HDD_CLAMP_OFF_BRANCH",
            format!("0x{OFF_CLAMP_BRANCH_OP:02X}u"),
        ),
        ("PICOFW_SSOT_HDD_OPCODE_BLS", format!("0x{OPCODE_BLS:02X}u")),
        ("PICOFW_SSOT_HDD_OPCODE_BRA", format!("0x{OPCODE_BRA:02X}u")),
        (
            "PICOFW_SSOT_HDD_DYNAMIC_MAX_2KB",
            format!("0x{DYNAMIC_UNCLAMPED_MAX_BLOCKS_2KB:08X}UL"),
        ),
        (
            "PICOFW_SSOT_MEIHFS_PRIMARY_FW_LBA",
            format!("0x{LBA_PARTITION_1_SECTOR:08X}UL"),
        ),
        (
            "PICOFW_SSOT_MEIHFS_MIRROR_DELTA_LBA",
            "0x00020000UL".to_string(),
        ),
        (
            "PICOFW_SSOT_DAVIS_IDENTIFY_BUF_VA",
            format!("0x{DAVIS_IDENTIFY_BUF_DEFAULT_VA:08X}UL"),
        ),
        (
            "PICOFW_SSOT_DAVIS_IDENTIFY_META_VA",
            format!("0x{DAVIS_IDENTIFY_META_DEFAULT_VA:08X}UL"),
        ),
        (
            "PICOFW_SSOT_DAVIS_IDENTIFY_SENTINEL",
            format!("0x{DAVIS_IDENTIFY_SENTINEL:08X}UL\n"),
        ),
    ];
    for (name, val) in addr_defs {
        write_padded_define(out, 35, name, val);
    }
}
