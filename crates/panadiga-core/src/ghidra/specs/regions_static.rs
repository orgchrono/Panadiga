//! Static AM34/EH55 fallback memory map region specifications (SSOT).

use super::{MAIN_APP_REGION_SIZE, MemoryRegionSpec};
use crate::constants::*;
use crate::re::bgo_unbrick::{PROG061_BASE_VA, PROG061_EXPECTED_SIZE};
use crate::re::main_passthrough::{
    DEV_SERIAL_ISR_CTX_PTR_VA, DEV_SERIAL_STATE_BASE_VA, MAIN_BASE_VA,
};

#[derive(Clone, Copy)]
struct RegionPerms {
    read: bool,
    write: bool,
    execute: bool,
    is_volatile: bool,
}

const PERMS_RWX: RegionPerms = RegionPerms {
    read: true,
    write: true,
    execute: true,
    is_volatile: false,
};
const PERMS_RX: RegionPerms = RegionPerms {
    read: true,
    write: false,
    execute: true,
    is_volatile: false,
};
const PERMS_RW: RegionPerms = RegionPerms {
    read: true,
    write: true,
    execute: false,
    is_volatile: false,
};
const PERMS_RW_VOLATILE: RegionPerms = RegionPerms {
    read: true,
    write: true,
    execute: false,
    is_volatile: true,
};

const fn region(name: &'static str, start: u32, size: u32, perms: RegionPerms) -> MemoryRegionSpec {
    MemoryRegionSpec {
        name,
        start,
        size,
        read: perms.read,
        write: perms.write,
        execute: perms.execute,
        is_volatile: perms.is_volatile,
    }
}

/// Complete deterministic memory region specification for AM34 / VEP79138K.
pub fn memory_region_specs() -> Vec<MemoryRegionSpec> {
    vec![
        region(
            "INTERNAL_SRAM",
            AM34_INTERNAL_SRAM_BASE,
            AM34_INTERNAL_SRAM_SIZE,
            PERMS_RWX,
        ),
        region(
            "CORE_MMIO",
            AM34_MMIO_BASE,
            AM34_MMIO_SIZE,
            PERMS_RW_VOLATILE,
        ),
        region("MAIN_SDRAM", AM34_SDRAM_BASE, AM34_SDRAM_SIZE, PERMS_RWX),
        region(
            "BOOT_BIN_RAM",
            AM34_BOOT_BIN_BASE,
            AM34_BOOT_BIN_SIZE,
            PERMS_RWX,
        ),
        region(
            "PROG061_FVU_RAM",
            PROG061_BASE_VA,
            PROG061_EXPECTED_SIZE as u32,
            PERMS_RWX,
        ),
        region(
            "DEV_SERIAL_DATA",
            DEV_SERIAL_STATE_BASE_VA & 0xFFFF_F000,
            0x0000_2000,
            PERMS_RW_VOLATILE,
        ),
        region(
            "DEV_SERIAL_ISR_CTX",
            DEV_SERIAL_ISR_CTX_PTR_VA & 0xFFFF_F000,
            0x0000_2000,
            PERMS_RW_VOLATILE,
        ),
        region(
            "MAIN_APP_RAM",
            MAIN_BASE_VA,
            MAIN_APP_REGION_SIZE,
            PERMS_RWX,
        ),
        region(
            "FLASH_NOR_IPL",
            AM34_FLASH_BASE,
            AM34_FLASH_IPL_SIZE,
            PERMS_RX,
        ),
        region("NVRAM_EEMUL", AM34_NVRAM_BASE, AM34_NVRAM_SIZE, PERMS_RW),
        region(
            "FLASH_NOR_CS1_IPL",
            AM34_FLASH_UNCACHED_BASE,
            AM34_EH55_FLASH_BGO_BASE - AM34_FLASH_UNCACHED_BASE,
            PERMS_RX,
        ),
        region(
            "FLASH_NOR_CS1_EH55_BGO",
            AM34_EH55_FLASH_BGO_BASE,
            AM34_EH55_FLASH_BGO_SIZE,
            PERMS_RW_VOLATILE,
        ),
        region(
            "FLASH_NOR_CS1_APP",
            AM34_FLASH_UNCACHED_APP_BASE,
            AM34_FLASH_UNCACHED_APP_SIZE,
            PERMS_RX,
        ),
        region(
            "NVRAM_UNCACHED",
            AM34_NVRAM_UNCACHED_BASE,
            AM34_NVRAM_SIZE,
            PERMS_RW,
        ),
        region(
            "AIOF_TBC_MMIO",
            AM34_AIOF_BASE,
            0x0000_1000,
            PERMS_RW_VOLATILE,
        ),
        region(
            "DAVIS_CH0_RESET_MMIO",
            AM34_DAVIS_IDE_BASE,
            AM34_DAVIS_MMIO_SIZE,
            PERMS_RW_VOLATILE,
        ),
        region(
            "DAVIS_IDE_PRI_MMIO",
            AM34_DAVIS_PRI_MMIO_BASE,
            AM34_DAVIS_MMIO_SIZE,
            PERMS_RW_VOLATILE,
        ),
        region(
            "DAVIS_CH1_RESET_MMIO",
            0x8900_0C00,
            AM34_DAVIS_MMIO_SIZE,
            PERMS_RW_VOLATILE,
        ),
        region(
            "DAVIS_IDE_SEC_MMIO",
            AM34_DAVIS_SEC_MMIO_BASE,
            AM34_DAVIS_MMIO_SIZE,
            PERMS_RW_VOLATILE,
        ),
        region(
            "SDCD_HOST_MMIO",
            AM34_SDCD_MMIO_BASE,
            AM34_SDCD_MMIO_SIZE,
            PERMS_RW_VOLATILE,
        ),
        region(
            "AVDD_DNR_MMIO",
            AM34_AVDD_BASE,
            0x0000_1000,
            PERMS_RW_VOLATILE,
        ),
        region(
            "SDRAM_UNCACHED_LO",
            AM34_SDRAM_UNCACHED_BASE,
            AM34_PROG061_SDRAM_UNCACHED_BASE - AM34_SDRAM_UNCACHED_BASE,
            PERMS_RWX,
        ),
        region(
            "PROG061_SDRAM_UNCACHED",
            AM34_PROG061_SDRAM_UNCACHED_BASE,
            PROG061_EXPECTED_SIZE as u32,
            PERMS_RWX,
        ),
        region(
            "SDRAM_UNCACHED_HI",
            AM34_PROG061_SDRAM_UNCACHED_BASE + PROG061_EXPECTED_SIZE as u32,
            AM34_SDRAM_SIZE
                - (AM34_PROG061_SDRAM_UNCACHED_BASE - AM34_SDRAM_UNCACHED_BASE)
                - PROG061_EXPECTED_SIZE as u32,
            PERMS_RWX,
        ),
        region(
            "ASIC_MMIO",
            AM34_ASIC_MMIO_BASE,
            0x0000_1000,
            PERMS_RW_VOLATILE,
        ),
        region(
            "WDBC_SYS_STATUS_MMIO",
            AM34_WDBC_REG,
            0x0000_1000,
            PERMS_RW_VOLATILE,
        ),
        region(
            "ASIC_MMIO_HI",
            AM34_WDBC_REG + 0x0000_1000,
            AM34_ASIC_MMIO_SIZE - 0x0000_2000,
            PERMS_RW_VOLATILE,
        ),
        region(
            "ATA_IDE_MMIO",
            AM34_PATA_MMIO_BASE,
            AM34_PATA_MMIO_SIZE,
            PERMS_RW_VOLATILE,
        ),
        region(
            "SC0_UART0_MMIO",
            AM34_SC0_BASE,
            AM34_SC0_SIZE,
            PERMS_RW_VOLATILE,
        ),
        region("IIC0_MMIO", AM34_IIC0_BASE, 0x0000_0100, PERMS_RW_VOLATILE),
        region("IIC1_MMIO", AM34_IIC1_BASE, 0x0000_0100, PERMS_RW_VOLATILE),
        region(
            "TBUS_IC7501_MMIO",
            AM34_IC7501_TBUS_BASE,
            0x0000_0100,
            PERMS_RW_VOLATILE,
        ),
    ]
}
