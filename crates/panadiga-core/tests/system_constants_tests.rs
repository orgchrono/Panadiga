use panadiga_core::constants::*;

#[test]
fn test_system_constants_integrity() {
    assert_eq!(SPANSION_FLASH_SIZE_BYTES, 8 * 1024 * 1024);
    assert_eq!(SPANSION_BOOTLOADER_SIZE_BYTES, 0x007F_0000);
    assert_eq!(SPANSION_NVRAM_BASE_OFFSET, 0x007F_0000);
    assert_eq!(SPANSION_NVRAM_SIZE_BYTES, 64 * 1024);
    assert_eq!(SPANSION_MICROSECTOR_SIZE, 8 * 1024);
    assert_eq!(SPANSION_MICROSECTOR_COUNT, 8);
    assert_eq!(SPANSION_MICROSECTOR_BASE_INDEX, 134);

    assert_eq!(
        PANASONIC_HDD_MBR_SIGNATURE,
        [0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x53, 0x48]
    );
    assert_eq!(
        PANASONIC_HDD_PARTITION_MAGIC,
        [0x51, 0x87, 0x13, 0x8D, 0x5B, 0x0A, 0xFB, 0x22]
    );

    assert_eq!(LBA_SECTOR_SIZE_BYTES, 512);
    assert_eq!(LBA_MIRROR_MBR_OFFSET, 0x01C0_0000);
    assert_eq!(LBA_MIRROR_MBR_SECTOR, 57344);
    assert_eq!(LBA_PARTITION_1_OFFSET, 0x0200_0000);
    assert_eq!(LBA_PARTITION_2_OFFSET, 0x0400_0000);

    assert_eq!(
        ECB_NULL_BLOCK_8B,
        [0xE5, 0xD1, 0xF3, 0x4A, 0x51, 0x8B, 0x26, 0x90]
    );
    assert_eq!(
        ECB_VIRGIN_FLASH_8B,
        [0x03, 0x50, 0x65, 0xC8, 0x7B, 0xB8, 0xE0, 0x90]
    );
}

#[test]
fn test_constants_memory_map_and_candidate_paths() {
    // Verify 12 architectural regions defined in SSOT (SYSTEM_MMIO split around lethal 0xC000100C..0xC000100F)
    assert_eq!(AM34_SYSTEM_MEMORY_REGIONS.len(), 12);

    let names: Vec<&str> = AM34_SYSTEM_MEMORY_REGIONS.iter().map(|r| r.name).collect();
    assert_eq!(
        names,
        vec![
            "INTERNAL_SRAM",
            "CORE_MMIO",
            "MAIN_SDRAM",
            "FLASH_NOR_IPL",
            "FLASH_NOR_UPPER_APP",
            "NVRAM_U99",
            "DAVIS_IDE_MMIO",
            "SYSTEM_MMIO_LO",
            "LETHAL_MMIO_FORBIDDEN",
            "SYSTEM_MMIO_HI",
            "AM34_OCD_MMIO",
            "SC0_UART0_MMIO",
        ]
    );

    let ipl = &AM34_SYSTEM_MEMORY_REGIONS[3];
    assert_eq!(
        (ipl.start, ipl.end, ipl.size_kb),
        (0x8000_0000, 0x8003_FFFF, 256)
    );
    let davis = &AM34_SYSTEM_MEMORY_REGIONS[6];
    assert_eq!(
        (davis.start, davis.end, davis.size_kb),
        (0x8900_0400, 0x8900_0FFF, 3)
    );
    let lethal = &AM34_SYSTEM_MEMORY_REGIONS[8];
    assert_eq!(
        (lethal.start, lethal.end, lethal.perms),
        (0xC000_100C, 0xC000_100F, "---")
    );
    let sc0 = &AM34_SYSTEM_MEMORY_REGIONS[11];
    assert_eq!(
        (sc0.start, sc0.end, sc0.size_kb),
        (0xD400_2000, 0xD400_201F, 1)
    );

    // Verify ASCII table generation
    let table = format_memory_map_table();
    assert!(table.contains("INTERNAL_SRAM"));
    assert!(table.contains("0x00000000"));
    assert!(table.contains("DAVIS_IDE_MMIO"));
    assert!(table.contains("0x89000400"));
    assert!(table.contains("LETHAL_MMIO_FORBIDDEN"));
    assert!(table.contains("AM34_OCD_MMIO"));
    assert!(table.contains("0xC0004000"));
    assert!(table.contains("SC0_UART0_MMIO"));
    assert!(table.contains("0xD4002000"));

    // Verify JSON array generation
    let json_val = get_am34_memory_map_json();
    assert!(json_val.is_array());
    let arr = json_val.as_array().unwrap();
    assert_eq!(arr.len(), 12);
    assert_eq!(arr[0]["name"], "INTERNAL_SRAM");
    assert_eq!(arr[0]["perms"], "rwx");

    // Verify candidate paths non-empty
    assert!(!CANDIDATE_HDD_RAW_BACKUP_PATHS.is_empty());
    assert!(!CANDIDATE_MANUALS_DIRS.is_empty());
}

#[test]
fn test_real_eh55_ver061_ssot_constants_and_geometry_invariants() {
    assert_eq!(SPANSION_S29JL064H_SECTOR_COUNT, 142);
    assert_eq!(
        8 * SPANSION_MICROSECTOR_SIZE
            + 126 * SPANSION_MAIN_SECTOR_SIZE_BYTES
            + 8 * SPANSION_MICROSECTOR_SIZE,
        SPANSION_FLASH_SIZE_BYTES
    );

    // Preserve PROG061 / Loader ver0.63 BGO region (31 x 64 KiB, non-overlapping 4 MiB NVRAM)
    assert_eq!(AM34_FLASH_BGO_BASE, 0x8420_0000);
    assert_eq!(AM34_FLASH_BGO_SIZE, 0x001F_0000);

    // Verified live DMR-EH55 IC5001 (Loader ver0.61 [06/03/06]) constants
    assert_eq!(AM34_EH55_BGO_TABLE_VA, 0x4403_37A4);
    assert_eq!(AM34_EH55_DRV_EXTRHEAD_BASE, 0x8408_0000);
    assert_eq!(AM34_EH55_FLASH_BGO_BASE, 0x8413_0000);
    assert_eq!(
        AM34_EH55_FLASH_BGO_SIZE,
        45 * SPANSION_MAIN_SECTOR_SIZE_BYTES as u32
    );
    assert_eq!(
        AM34_EH55_FLASH_BGO_BASE + AM34_EH55_FLASH_BGO_SIZE,
        AM34_EH55_UPPER_EEMUL_BASE
    );
    assert_eq!(AM34_EH55_UPPER_EEMUL_BASE, 0x8440_0000);
    assert_eq!(AM34_EH55_UPPER_EEMUL_SIZE, 0x0040_0000);
    assert_eq!(
        AM34_EH55_UPPER_EEMUL_BASE + AM34_EH55_UPPER_EEMUL_SIZE,
        AM34_FLASH_UNCACHED_BASE + AM34_FLASH_SIZE
    );
    assert_eq!(AM34_PROG061_SDRAM_UNCACHED_BASE, 0x9040_0000);
    assert_eq!(
        AM34_PROG061_SDRAM_UNCACHED_BASE,
        AM34_SDRAM_UNCACHED_BASE + (AM34_PROG061_BASE_VA & 0x03FF_FFFF)
    );
}
