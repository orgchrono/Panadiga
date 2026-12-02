#![deny(unsafe_code)]

//! Layout, fingerprint, and authorization TS interfaces.

pub(super) const TS_PROFILES_TYPES_MODELS: &str = r#"export interface OffsetRange {
  readonly start: string;
  readonly end: string;
}

export interface AddressReloc {
  readonly from: string;
  readonly to: string;
}

export interface BytePatchEntry {
  readonly offset: string;
  readonly expect: string;
  readonly replace: string;
  readonly note?: string | null;
}

export interface ProgBgoRetargetSpec {
  readonly target_geometry_id: string;
  readonly expected_prog_size: number;
  readonly bgo_table_offset: string;
  readonly bgo_table_marker: string;
  readonly detect_logical_sectors: string;
  readonly detect_flash_base: string;
  readonly bgo_table_words: readonly string[];
  readonly bgo_sum_beq_offset: string;
  readonly nfrom_drv_start: string;
  readonly nfrom_drv_end: string;
  readonly nfrom_drv_uncompressed_bytes: number;
  readonly nfrom_drv_blob_relpath: string;
  readonly nfrom_drv_uncompressed_sha256: string;
  readonly nop_fill_byte: string;
  readonly bss_zero_end_offset: string;
  readonly orig_bss_zero_end: string;
  readonly target_bss_zero_end: string;
  readonly init2_call_offset: string;
  readonly orig_init2_rel32: string;
  readonly target_init2_rel32: string;
  readonly hi_ram_ranges: readonly OffsetRange[];
  readonly hi_ram_relocs: readonly AddressReloc[];
  readonly byte_patches: readonly BytePatchEntry[];
}

export interface BinaryPatchSiteSpec {
  readonly name: string;
  readonly description: string;
  readonly nor_offset?: string | null;
  readonly va: string;
  readonly expect_hex: string;
  readonly replace_hex: string;
  readonly symbol_ref?: string | null;
  readonly tv_profiles?: readonly string[];
}

export interface SataBridgeResetSpec {
  readonly target_name: string;
  readonly base_va: string;
  readonly expected_size: number;
  readonly factory_wait_ms: number;
  readonly patched_wait_ms: number;
  readonly sleep_callee_va: string;
  readonly site: BinaryPatchSiteSpec;
  readonly orig_sha256?: string | null;
  readonly patched_sha256?: string | null;
}

export interface NorLoaderSataBridgeResetSpec {
  readonly target_name: string;
  readonly nor_dump_repaired_sha256?: string | null;
  readonly base_va: string;
  readonly expected_nor_size: number;
  readonly factory_wait_ms: number;
  readonly patched_wait_ms: number;
  readonly sleep_callee_nor_offset?: string | null;
  readonly sleep_callee_va: string;
  readonly site: BinaryPatchSiteSpec;
  readonly nor_sata300ms_sha256?: string | null;
}

export interface NorCryptoAnchorsSpec {
  readonly sbox_256b_nor_offset: string;
  readonly sbox_256b_va: string;
  readonly sbox_xref_nor_offset: string;
  readonly keysched_fn_nor_offset: string;
  readonly encrypt_fn_nor_offset: string;
  readonly f_func_nor_offset: string;
  readonly keysched_iv_nor_offset: string;
  readonly keysched_iv_hex: string;
  readonly key_material_nor_offset: string;
  readonly feistel_key_id: string;
  readonly feistel_key_u64: string;
  readonly verified_full_roundtrip_sha256: string;
}

export interface AvddVerifiedMmioMapSpec {
  readonly source_table_va: string;
  readonly entry_count: number;
  readonly INTMASK0: string;
  readonly INTMASK1: string;
  readonly INTMASK2: string;
  readonly BSIINIT: string;
  readonly DACOUT1: string;
  readonly DACOUT2: string;
  readonly DACOUT3: string;
  readonly DACOUT4: string;
  readonly DACOUT5: string;
  readonly STUPLEVEL0: string;
  readonly STUPLEVEL1: string;
  readonly STUPLEVEL2: string;
  readonly VOUTMODE0: string;
  readonly VOUTMODE1: string;
  readonly VOUTMODE2: string;
  readonly VOUTMODE3: string;
  readonly VOUTMODE4: string;
  readonly VOUTMODE5: string;
  readonly VOUTMODE6: string;
  readonly BURSTLEV: string;
  readonly INTMASKA: string;
  readonly Avdd_com_SetVdacOut_va: string;
  readonly dco_vdac_all_on_table_va: string;
}

export interface NorFromSdTrapBypassSpec {
  readonly va: string;
  readonly expect_hex: string;
  readonly replace_hex: string;
  readonly description: string;
}

export interface HddAutobootSymbolsSpec {
  readonly dcache_purge_va: string;
  readonly uart0_getc_nb_va: string;
  readonly uart0_printf_va: string;
  readonly check_update_flag_va: string;
  readonly hdd_max_lba_va: string;
  readonly hdd_read_va: string;
  readonly sd_init_va: string;
  readonly stop_timer_irq_va: string;
  readonly feistel_decrypt_va: string;
  readonly extrhead_get_size_va: string;
  readonly extrhead_check_hdr_va: string;
  readonly extrhead_is_comp_va: string;
  readonly extrhead_get_src_va: string;
  readonly extrhead_get_entry_va: string;
  readonly extrhead_uncomp_va: string;
  readonly fat_mount_va: string;
  readonly fat_open_va: string;
  readonly fat_close_va: string;
  readonly disable_irq_va: string;
  readonly memcpy_va: string;
  readonly sleep_10ms_va: string;
}

export interface HddAutobootSpec {
  readonly base_va: string;
  readonly expected_size: number;
  readonly hook_offset: string;
  readonly hook_expect_hex: string;
  readonly payload_offset: string;
  readonly expected_main_adler32_offset?: string | null;
  readonly expected_main_adler32_value?: string | null;
  readonly forcefvu_trigger_file?: string | null;
  readonly norfrom_sd_trap_bypass?: NorFromSdTrapBypassSpec | null;
  readonly require_reset_fix_1000ms: boolean;
  readonly uart_abort_polls: number;
  readonly uart_poll_ticks_10ms: number;
  readonly hdd_primary_lba: string;
  readonly hdd_mirror_lba_delta: string;
  readonly hdd_probe_sectors: number;
  readonly feistel_crypt_span: string;
  readonly main_va_min: string;
  readonly main_va_max: string;
  readonly dcache_purge_base: string;
  readonly dcache_purge_len: string;
  readonly sd_info_bss_va: string;
  readonly hdd_dma_buf_va: string;
  readonly fvu_load_uncached_va: string;
  readonly norfrom_fvu_base_va: string;
  readonly symbols: HddAutobootSymbolsSpec;
}

export interface MainBgoRetargetAnchors {
  readonly factory_geometry_id: string;
  readonly target_geometry_id: string;
  readonly nfd_text_base_va: string;
  readonly rodata_table_base_va: string;
  readonly bss_nfd_ctrl_base_va: string;
  readonly bss_reserved_base_va: string;
  readonly bss_cached_end_site_va: string;
  readonly bss_cached_end_orig: string;
  readonly crt0_uncached_end_site_va: string;
  readonly sbrk_uncached_end_site_va: string;
  readonly bss_uncached_end_orig: string;
  readonly cave_va: string;
}

export interface ProgBgoUnbrickSpec {
  readonly base_va: string;
  readonly expected_size: number;
  readonly nfrom_format_va: string;
  readonly panamon1_entry_va: string;
  readonly bgo_sum_site: BinaryPatchSiteSpec;
  readonly devinfo_site: BinaryPatchSiteSpec;
  readonly bgo_init_call_site: BinaryPatchSiteSpec;
  readonly bgo_fail_hook_autoformat_site: BinaryPatchSiteSpec;
  readonly bgo_fail_hook_monitor_site: BinaryPatchSiteSpec;
}

export interface MainBuildSpec {
  readonly build_id: string;
  readonly slot_name: string;
  readonly frm_version_u16: string;
  readonly frm_version_u16_pc?: string | null;
  readonly base_va: string;
  readonly unpacked_size: number;
  readonly region_tv_standard?: string | null;
  readonly model_markers?: readonly string[];
  readonly chassis_family?: string | null;
  readonly native_bgo_geometry_id: string;
  readonly native_bgo_detect_va?: string | null;
  readonly native_bgo_flash_base_va?: string | null;
  readonly supports_bgo_retarget_to?: readonly string[];
  readonly bgo_retarget_anchors?: MainBgoRetargetAnchors | null;
  readonly fmu_devinfo_site?: BinaryPatchSiteSpec | null;
  readonly sata_bridge_reset_spec?: SataBridgeResetSpec | null;
  readonly av_passthrough_sites?: readonly BinaryPatchSiteSpec[];
  readonly region_localization_sites?: readonly BinaryPatchSiteSpec[];
  readonly unpacked_sha256?: string | null;
  readonly patched_unpacked_sha256?: string | null;
  readonly patched_adler32_stride16?: string | null;
}

export interface FirmwareTrainProfile {
  readonly id: string;
  readonly soc_core_ref?: string | null;
  readonly loader_version: string;
  readonly loader_date?: string | null;
  readonly loader_profile_key: string;
  readonly loader_fingerprint?: LoaderFingerprint | null;
  readonly frm?: FrmContainerSpec | null;
  readonly prog_load_va?: string | null;
  readonly main_load_va?: string | null;
  readonly drv_load_va?: string | null;
  readonly symbols?: Readonly<Record<string, string>>;
  readonly sd_boot_filenames?: readonly string[];
  readonly digadiag_raw_bytes?: number | null;
  readonly media_refs?: readonly string[];
  readonly digadiag_spec?: DigadiagSpec | null;
  readonly pana_rebuild_recipe?: PanaRebuildRecipe | null;
  readonly bgo_retarget_spec?: ProgBgoRetargetSpec | null;
  readonly bgo_native_spec?: ProgBgoNativeSpec | null;
  readonly prog_bgo_unbrick_spec?: ProgBgoUnbrickSpec | null;
  readonly prog_sata_bridge_reset_spec?: SataBridgeResetSpec | null;
  readonly nor_loader_sata_bridge_reset_spec?: NorLoaderSataBridgeResetSpec | null;
  readonly hdd_autoboot_spec?: HddAutobootSpec | null;
  readonly main_builds?: readonly MainBuildSpec[];
  readonly nor_crypto_anchors?: NorCryptoAnchorsSpec | null;
  readonly avdd_mv3base_verified_mmio_map?: AvddVerifiedMmioMapSpec | null;
  readonly evidence: ClaimEvidence;
}

export interface RegionSignature {
  readonly marker_byte_offset: number;
  readonly marker_value: string;
}

export interface NorRegion {
  readonly kind: NorRegionKind;
  readonly start_offset: string;
  readonly end_offset: string;
  readonly policy: NorRegionPolicy;
  readonly tag?: string | null;
  readonly signature?: RegionSignature | null;
  readonly bgo_max_pid?: number | null;
}

export interface NorLayoutProfile {
  readonly id: string;
  readonly flash_ref: string;
  readonly train_ref: string;
  readonly regions: readonly NorRegion[];
  readonly evidence: ClaimEvidence;
}

export interface MediaFormatProfile {
  readonly id: string;
  readonly media_kind: string;
  readonly filesystem: string;
  readonly partition_type: string;
  readonly sector_size: number;
  readonly start_lba: number;
  readonly default_volume_mb: number;
  readonly root_filenames: readonly string[];
  readonly magic_hex: string;
  readonly write_speed_policy: string;
  readonly evidence: ClaimEvidence;
}

export interface BoardProfile {
  readonly id: string;
  readonly pcb_code: string;
  readonly service_module_code?: string | null;
  readonly soc_ref?: string | null;
  readonly flash_ref?: string | null;
  readonly eeprom_refs?: readonly string[];
  readonly p7501_header_present: boolean;
  readonly has_hdd_interface: boolean;
  readonly has_sd_slot: boolean;
  readonly evidence: ClaimEvidence;
}

export interface ModelClaims {
  readonly board: ClaimEvidence;
  readonly flash_chip: ClaimEvidence;
  readonly nor_layout: ClaimEvidence;
  readonly train: ClaimEvidence;
  readonly eeprom: ClaimEvidence;
}

export interface ModelProfileManifest {
  readonly model_id: string;
  readonly family_label: string;
  readonly series: string;
  readonly region_suffix?: string | null;
  readonly tv_standard?: string | null;
  readonly hw_code?: string | null;
  readonly board_ref?: string | null;
  readonly train_ref?: string | null;
  readonly nor_layout_ref?: string | null;
  readonly exact_aliases?: readonly string[];
  readonly fixture_ref?: string | null;
  readonly claims: ModelClaims;
}

export interface CapabilitySummary {
  readonly inspectReadOnly: boolean;
  readonly nvramSanitizeOfflineCow: boolean;
  readonly nvramWriteLive: boolean;
  readonly upperNorPatchOfflineCow: boolean;
  readonly upperNorWriteLive: boolean;
  readonly officialFrmPassThrough: boolean;
  readonly customRecoveryMedia: boolean;
  readonly labOverrideOfflineCowEligible: boolean;
}

export interface InterpolatedRegionVariant {
  readonly regionCode: string;
  readonly tvStandard: string;
  readonly videoLineSystem: string;
  readonly aiofVmodeselHex: string;
  readonly dvdRegionCode: number;
  readonly oemMarker: string;
  readonly acMainsSpec: string;
  readonly tunerSystem: string;
  readonly interpolatedHwCode?: string | null;
}

export interface ResolvedModelProfile {
  readonly manifest: ModelProfileManifest;
  readonly board: BoardProfile | null;
  readonly socCore: SocCoreProfile | null;
  readonly soc: SocProfile | null;
  readonly flashChip: FlashChipProfile | null;
  readonly eepromChips: readonly EepromChipProfile[];
  readonly firmwareTrain: FirmwareTrainProfile | null;
  readonly norLayout: NorLayoutProfile | null;
  readonly mediaFormats: readonly MediaFormatProfile[];
  readonly nvramCachedVaHex: string | null;
  readonly nvramUncachedVaHex: string | null;
  readonly iplProtectedRangeHex: string | null;
  readonly bgoSectorRangeDerived: string | null;
  readonly nvramSectorRangeDerived: string | null;
  readonly derivedSectorGeometry: string | null;
  readonly regionalVariants?: readonly InterpolatedRegionVariant[];
  readonly activeRegion?: InterpolatedRegionVariant | null;
  readonly effectiveCapabilities: CapabilitySummary;
}

export interface RegistryValidationReport {
  readonly valid: boolean;
  readonly socCoreCount: number;
  readonly socCount: number;
  readonly flashChipCount: number;
  readonly eepromChipCount: number;
  readonly firmwareTrainCount: number;
  readonly norLayoutCount: number;
  readonly mediaFormatCount: number;
  readonly boardCount: number;
  readonly modelCount: number;
  readonly checksRun: number;
  readonly checksFailed: number;
  readonly safetyChecksPassed: number;
  readonly errors: readonly string[];
}

export interface FingerprintCandidate {
  readonly modelId: string;
  readonly matchedProbe: string;
  readonly confidenceBps: number;
}

export interface NorFingerprintReport {
  readonly detectedModel: string | null;
  readonly displayLabel: string;
  readonly isSizeOnly: boolean;
  readonly matchedProbe: string | null;
  readonly hasEemulF1Marker: boolean;
  readonly dumpSizeBytes: number;
  readonly candidates: readonly FingerprintCandidate[];
}

export const P7501_SSOT_CLI_LINE_MAX = 512 as const;
export const P7501_SSOT_MAX_FAST_WRITE_BYTES = 128 as const;
export const P7501_SSOT_FAST_STUB_PAGE_BYTES = 256 as const;
"#;
