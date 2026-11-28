//! Compiled firmware train contracts (bootloaders, `.FRM` TOC geometry, Feistel ciphers, SDRAM load VAs, and binary symbols).

use super::evidence::ClaimEvidence;
use super::patch_specs::{
    HddAutobootSpec, MainBuildSpec, NorLoaderSataBridgeResetSpec, ProgBgoUnbrickSpec,
    SataBridgeResetSpec,
};
use crate::hex_serde::{hex_i32, hex_u8, hex_u32, hex_u32_map, hex_u32_vec, opt_hex_u32};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Expected bootloader banner fingerprint inside `0x000000..0x03FFFF`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LoaderFingerprint {
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub offset_start: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub offset_end: u32,
    pub ascii_marker: String,
}

/// Container and symmetric cipher parameters for `.FRM` / SD / CD recovery images.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FrmContainerSpec {
    #[serde(default)]
    pub toc_entry_bytes: Option<u32>,
    #[serde(default, with = "opt_hex_u32")]
    #[schemars(with = "Option<String>")]
    pub toc_size: Option<u32>,
    #[serde(default)]
    pub cipher: Option<String>,
    #[serde(default)]
    pub key_id: Option<String>,
    #[serde(default)]
    pub official_frm_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rebuilt_sd_frm_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rebuilt_sd_frm_bytes: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rebuilt_dvd_frm_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rebuilt_release: Option<String>,
}

/// Cryptographic / integrity trust model verified for SD diagnostic RAM `DIGADIAG.FRM` boot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DigadiagTrustModel {
    Checksum32Only,
    EncryptedToc,
    RsaSigned,
    Unknown,
}

/// SD diagnostic RAM `DIGADIAG.FRM` specification declared per firmware train.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DigadiagSpec {
    pub format: String,
    pub filename: String,
    pub exact_bytes: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub load_va: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub entry_va: u32,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "opt_hex_u32")]
    #[schemars(with = "Option<String>")]
    pub panamon1_entry_va: Option<u32>,
    pub bgo_geometry_target: String,
    pub fvu_decoupled_mode: String,
    pub sd_media_requirement: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trust_model: Option<DigadiagTrustModel>,
}

/// Slot entry sourced from `PANA_DVD.FRM` for deterministic `PANA__SD.FRM` reconstruction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanaDvdSourceSlot {
    pub slot_name: String,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub offset: u32,
    pub size: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub checksum32: u32,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "opt_hex_u32")]
    #[schemars(with = "Option<String>")]
    pub extrhead_adler32_stride16: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub patches_applied: Vec<String>,
}

/// Container rebuild recipe defining `PANA__SD.FRM` / `PANA_DVD.FRM` assembly from live dumps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanaRebuildRecipe {
    pub output_container: String,
    pub toc_format: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[serde(default)]
    pub family_aliases: Vec<String>,
    #[serde(with = "hex_u8")]
    #[schemars(with = "String")]
    pub model_prefix_byte: u8,
    #[serde(default)]
    pub sources_from_panamon_dump: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources_from_pana_dvd: Vec<PanaDvdSourceSlot>,
}

/// Native BGO table specification inside a `PROG` binary when no geometry retarget is needed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProgBgoNativeSpec {
    pub native_geometry_id: String,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub bgo_table_offset: u32,
    pub retarget_required: bool,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub bgo_table_marker: u32,
    #[serde(with = "hex_u32_vec")]
    #[schemars(with = "Vec<String>")]
    pub bgo_table_words: Vec<u32>,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub detect_flash_base: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub detect_flash_end: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub detect_logical_sectors: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub expected_prog_size: u32,
}

/// Half-open byte offset range `[start, end)` inside an unpacked `PROG` binary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OffsetRange {
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub start: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub end: u32,
}

/// 32-bit SDRAM pointer relocation mapping (`from -> to`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddressReloc {
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub from: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub to: u32,
}

/// Verified single-byte immediate patch (`offset: expect -> replace`) inside a retargeted `PROG`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BytePatchEntry {
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub offset: u32,
    #[serde(with = "hex_u8")]
    #[schemars(with = "String")]
    pub expect: u8,
    #[serde(with = "hex_u8")]
    #[schemars(with = "String")]
    pub replace: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Pure SSOT recipe to retarget a donor `PROG` binary from a factory baseline BGO geometry to a target flash geometry (e.g. `BGO_45SEC_8MB_0X84130000`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProgBgoRetargetSpec {
    pub target_geometry_id: String,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub expected_prog_size: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub bgo_table_offset: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub bgo_table_marker: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub detect_logical_sectors: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub detect_flash_base: u32,
    #[serde(with = "hex_u32_vec")]
    #[schemars(with = "Vec<String>")]
    pub bgo_table_words: Vec<u32>,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub bgo_sum_beq_offset: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub nfrom_drv_start: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub nfrom_drv_end: u32,
    pub nfrom_drv_uncompressed_bytes: u32,
    pub nfrom_drv_blob_relpath: String,
    pub nfrom_drv_uncompressed_sha256: String,
    #[serde(with = "hex_u8")]
    #[schemars(with = "String")]
    pub nop_fill_byte: u8,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub bss_zero_end_offset: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub orig_bss_zero_end: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub target_bss_zero_end: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub init2_call_offset: u32,
    #[serde(with = "hex_i32")]
    #[schemars(with = "String")]
    pub orig_init2_rel32: i32,
    #[serde(with = "hex_i32")]
    #[schemars(with = "String")]
    pub target_init2_rel32: i32,
    pub hi_ram_ranges: Vec<OffsetRange>,
    pub hi_ram_relocs: Vec<AddressReloc>,
    pub byte_patches: Vec<BytePatchEntry>,
}

/// NOR flash Feistel-64 / S-box / key-schedule cryptographic anchors for a bootloader train.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NorCryptoAnchorsSpec {
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub sbox_256b_nor_offset: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub sbox_256b_va: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub sbox_xref_nor_offset: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub keysched_fn_nor_offset: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub encrypt_fn_nor_offset: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub f_func_nor_offset: u32,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub keysched_iv_nor_offset: u32,
    pub keysched_iv_hex: String,
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub key_material_nor_offset: u32,
    pub feistel_key_id: String,
    pub feistel_key_u64: String,
    pub verified_full_roundtrip_sha256: String,
}

/// Verified MV3BASE AVDD register MMIO map extracted from MAIN firmware (`0x8980_0400..`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AvddVerifiedMmioMapSpec {
    #[serde(with = "hex_u32")]
    #[schemars(with = "String")]
    pub source_table_va: u32,
    pub entry_count: u32,
    #[serde(rename = "INTMASK0", with = "hex_u32")]
    #[schemars(with = "String")]
    pub intmask0: u32,
    #[serde(rename = "INTMASK1", with = "hex_u32")]
    #[schemars(with = "String")]
    pub intmask1: u32,
    #[serde(rename = "INTMASK2", with = "hex_u32")]
    #[schemars(with = "String")]
    pub intmask2: u32,
    #[serde(rename = "BSIINIT", with = "hex_u32")]
    #[schemars(with = "String")]
    pub bsiinit: u32,
    #[serde(rename = "DACOUT1", with = "hex_u32")]
    #[schemars(with = "String")]
    pub dacout1: u32,
    #[serde(rename = "DACOUT2", with = "hex_u32")]
    #[schemars(with = "String")]
    pub dacout2: u32,
    #[serde(rename = "DACOUT3", with = "hex_u32")]
    #[schemars(with = "String")]
    pub dacout3: u32,
    #[serde(rename = "DACOUT4", with = "hex_u32")]
    #[schemars(with = "String")]
    pub dacout4: u32,
    #[serde(rename = "DACOUT5", with = "hex_u32")]
    #[schemars(with = "String")]
    pub dacout5: u32,
    #[serde(rename = "STUPLEVEL0", with = "hex_u32")]
    #[schemars(with = "String")]
    pub stuplevel0: u32,
    #[serde(rename = "STUPLEVEL1", with = "hex_u32")]
    #[schemars(with = "String")]
    pub stuplevel1: u32,
    #[serde(rename = "STUPLEVEL2", with = "hex_u32")]
    #[schemars(with = "String")]
    pub stuplevel2: u32,
    #[serde(rename = "VOUTMODE0", with = "hex_u32")]
    #[schemars(with = "String")]
    pub voutmode0: u32,
    #[serde(rename = "VOUTMODE1", with = "hex_u32")]
    #[schemars(with = "String")]
    pub voutmode1: u32,
    #[serde(rename = "VOUTMODE2", with = "hex_u32")]
    #[schemars(with = "String")]
    pub voutmode2: u32,
    #[serde(rename = "VOUTMODE3", with = "hex_u32")]
    #[schemars(with = "String")]
    pub voutmode3: u32,
    #[serde(rename = "VOUTMODE4", with = "hex_u32")]
    #[schemars(with = "String")]
    pub voutmode4: u32,
    #[serde(rename = "VOUTMODE5", with = "hex_u32")]
    #[schemars(with = "String")]
    pub voutmode5: u32,
    #[serde(rename = "VOUTMODE6", with = "hex_u32")]
    #[schemars(with = "String")]
    pub voutmode6: u32,
    #[serde(rename = "BURSTLEV", with = "hex_u32")]
    #[schemars(with = "String")]
    pub burstlev: u32,
    #[serde(rename = "INTMASKA", with = "hex_u32")]
    #[schemars(with = "String")]
    pub intmaska: u32,
    #[serde(rename = "Avdd_com_SetVdacOut_va", with = "hex_u32")]
    #[schemars(with = "String")]
    pub avdd_com_set_vdac_out_va: u32,
    #[serde(rename = "dco_vdac_all_on_table_va", with = "hex_u32")]
    #[schemars(with = "String")]
    pub dco_vdac_all_on_table_va: u32,
}

/// Firmware build/train profile independent of silicon ISA (`loader_ver061`, `loader_ver018`, `prog071`, etc.).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FirmwareTrainProfile {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soc_core_ref: Option<String>,
    pub loader_version: String,
    #[serde(default)]
    pub loader_date: Option<String>,
    pub loader_profile_key: String,
    #[serde(default)]
    pub loader_fingerprint: Option<LoaderFingerprint>,
    #[serde(default)]
    pub frm: Option<FrmContainerSpec>,
    #[serde(default, with = "opt_hex_u32")]
    #[schemars(with = "Option<String>")]
    pub prog_load_va: Option<u32>,
    #[serde(default, with = "opt_hex_u32")]
    #[schemars(with = "Option<String>")]
    pub main_load_va: Option<u32>,
    #[serde(default, with = "opt_hex_u32")]
    #[schemars(with = "Option<String>")]
    pub drv_load_va: Option<u32>,
    #[serde(default, with = "hex_u32_map")]
    #[schemars(with = "BTreeMap<String, String>")]
    pub symbols: BTreeMap<String, u32>,
    #[serde(default)]
    pub sd_boot_filenames: Vec<String>,
    #[serde(default)]
    pub digadiag_raw_bytes: Option<u32>,
    #[serde(default)]
    pub media_refs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digadiag_spec: Option<DigadiagSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pana_rebuild_recipe: Option<PanaRebuildRecipe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bgo_retarget_spec: Option<ProgBgoRetargetSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bgo_native_spec: Option<ProgBgoNativeSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prog_bgo_unbrick_spec: Option<ProgBgoUnbrickSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prog_sata_bridge_reset_spec: Option<SataBridgeResetSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nor_loader_sata_bridge_reset_spec: Option<NorLoaderSataBridgeResetSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hdd_autoboot_spec: Option<HddAutobootSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub main_builds: Vec<MainBuildSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nor_crypto_anchors: Option<NorCryptoAnchorsSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avdd_mv3base_verified_mmio_map: Option<AvddVerifiedMmioMapSpec>,
    pub evidence: ClaimEvidence,
}
