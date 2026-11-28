//! Region rule, diagnostic signature, and loader fingerprint SSOT tables for `PicoFW` C11 header generation.

/// Canonical regional model suffixes projected from `panadiga_profiles::region` into C11 `.rodata`.
pub(super) const CANONICAL_REGION_SUFFIXES: &[&str] = &[
    "LB", "LBS", "P", "VP", "PC", "EC", "EB", "EG", "EP", "EF", "EE", "GC", "GCS", "GN",
];

pub(super) struct PicoRegionRuleSpec {
    pub suffix: &'static str,
    pub tv_standard: String,
    pub line_system: String,
    pub aiof_vmodesel: u16,
    pub dvd_region: u8,
    pub oem_marker: char,
    pub ic3001_addr7_primary: u8,
    pub ic3001_addr7_alt: u8,
}

pub(super) fn pico_region_rule_specs() -> Vec<PicoRegionRuleSpec> {
    CANONICAL_REGION_SUFFIXES
        .iter()
        .map(|&code| {
            let v =
                panadiga_profiles::region::interpolate_region_variant(code, "DMR-EH55", "", None);
            let aiof_vmodesel =
                u16::from_str_radix(v.aiof_vmodesel_hex.trim_start_matches("0x"), 16)
                    .expect("valid aiof_vmodesel hex");
            let oem_marker = v.oem_marker.chars().next().unwrap_or('E');
            let (ic3001_addr7_primary, ic3001_addr7_alt) =
                if matches!(code, "LB" | "LBS" | "P" | "VP" | "PC") {
                    (0x48, 0x49)
                } else {
                    (0x4A, 0x48)
                };
            PicoRegionRuleSpec {
                suffix: code,
                tv_standard: v.tv_standard,
                line_system: v.video_line_system,
                aiof_vmodesel,
                dvd_region: v.dvd_region_code,
                oem_marker,
                ic3001_addr7_primary,
                ic3001_addr7_alt,
            }
        })
        .collect()
}

/// Canonical UART boot diagnostic signature rule (`needle`, `c11_event_macro`).
pub const DIAG_SIGNATURE_RULES: &[(&str, &str)] = &[
    ("DDR CHECK: OK", "PICOFW_SSOT_DIAG_EVT_DDR_OK"),
    ("serial boot mode", "PICOFW_SSOT_DIAG_EVT_SERIAL_BOOT"),
    ("... SD init end", "PICOFW_SSOT_DIAG_EVT_SD_HW_OK"),
    ("-91006", "PICOFW_SSOT_DIAG_EVT_SD_ERR"),
    ("-90002", "PICOFW_SSOT_DIAG_EVT_SD_ERR"),
    ("-90001", "PICOFW_SSOT_DIAG_EVT_SD_ERR"),
    ("FAT Mount failed", "PICOFW_SSOT_DIAG_EVT_FAT_FAIL"),
    ("FAT Open(", "PICOFW_SSOT_DIAG_EVT_FAT_FAIL"),
    (
        "SD diag load failed",
        "PICOFW_SSOT_DIAG_EVT_SD_DIAG_LOAD_FAIL",
    ),
    (
        "diag loader uncompress failed",
        "PICOFW_SSOT_DIAG_EVT_SD_UNCOMPRESS_FAIL",
    ),
    (
        "fvu uncompress failed",
        "PICOFW_SSOT_DIAG_EVT_SD_UNCOMPRESS_FAIL",
    ),
    ("no header!", "PICOFW_SSOT_DIAG_EVT_SD_UNCOMPRESS_FAIL"),
    ("no footer!", "PICOFW_SSOT_DIAG_EVT_SD_UNCOMPRESS_FAIL"),
    (
        "check sum mismatch",
        "PICOFW_SSOT_DIAG_EVT_SD_UNCOMPRESS_FAIL",
    ),
    ("*** start diag ***", "PICOFW_SSOT_DIAG_EVT_DIAG_EXEC"),
    ("diag loader is preserved", "PICOFW_SSOT_DIAG_EVT_DIAG_EXEC"),
    ("** open tray **", "PICOFW_SSOT_DIAG_EVT_ODD_OPEN"),
    ("can not close tray", "PICOFW_SSOT_DIAG_EVT_ODD_TRAY_FAIL"),
    ("80045300", "PICOFW_SSOT_DIAG_EVT_ODD_TRAY_FAIL"),
    ("80040904", "PICOFW_SSOT_DIAG_EVT_CD_APC_ERR"),
    ("83A7", "PICOFW_SSOT_DIAG_EVT_CD_APC_ERR"),
    ("BGO driver init failed", "PICOFW_SSOT_DIAG_EVT_BGO_FAIL"),
    ("hung-up time changed", "PICOFW_SSOT_DIAG_EVT_HUNG_U99"),
    ("PANAMON1>", "PICOFW_SSOT_DIAG_EVT_PANAMON"),
];

pub(super) const FLASH_CHIPS_ORDER: &[(&str, &str)] = &[
    ("spansion_s29jl064h_8mb", "PICOFW_FLASH_ID_S29JL064H_8MB"),
    (
        "spansion_s29jl032h_4mb_top",
        "PICOFW_FLASH_ID_S29JL032H_4MB",
    ),
    (
        "spansion_s29al032d_4mb_top",
        "PICOFW_FLASH_ID_S29AL032D_4MB",
    ),
    (
        "spansion_s29al016d_2mb_top",
        "PICOFW_FLASH_ID_S29AL016D_2MB",
    ),
    ("spansion_s29gl128n_16mb", "PICOFW_FLASH_ID_S29GL128N_16MB"),
    (
        "macronix_mx29lv320_4mb_bottom",
        "PICOFW_FLASH_ID_MX29LV320B_4MB",
    ),
    (
        "macronix_mx29lv320_4mb_top",
        "PICOFW_FLASH_ID_MX29LV320T_4MB",
    ),
    ("oki_mr27v802_1mb_otp", "PICOFW_FLASH_ID_OKI_MR27V802_1MB"),
];

pub(super) const TARGET_PROFILES_ORDER: &[(&str, &str)] = &[
    ("DMR-EH55", "PICOFW_TARGET_PROFILE_DMR_EH55"),
    ("DMR-ES35V", "PICOFW_TARGET_PROFILE_DMR_ES35V"),
    ("DMR-EZ485V", "PICOFW_TARGET_PROFILE_DMR_EZ485V"),
    ("DMR-ES10", "PICOFW_TARGET_PROFILE_DMR_ES10"),
];

pub(super) const LOADER_FINGERPRINTS: &[(&str, &str, &str, bool)] = &[
    (
        "Loader ver0.61",
        "DMR-EH55",
        "PICOFW_TARGET_PROFILE_DMR_EH55",
        false,
    ),
    (
        "ver0.18",
        "DMR-ES35V",
        "PICOFW_TARGET_PROFILE_DMR_ES35V",
        true,
    ),
    (
        "EZ485",
        "DMR-EZ485V",
        "PICOFW_TARGET_PROFILE_DMR_EZ485V",
        true,
    ),
    ("ES10", "DMR-ES10", "PICOFW_TARGET_PROFILE_DMR_ES10", true),
];
