//! Hardware & Firmware Single Source of Truth (SSOT)
//!
//! Shared across CLI, Desktop/Android UI (`apps/desktop/src-tauri`), MCP server, and RAG engine.

pub mod catalog;
pub mod digaos_header;
pub mod events;
pub mod fingerprint;
pub mod pico_header;
pub mod profiles_codegen;
pub mod registry;
pub mod spec;
pub mod ts_codegen;

pub use catalog::{
    DigaModelProfileDto, detect_diga_model_from_slice, get_diga_model_catalog_dto,
    is_valid_nor_flash_size,
};
pub use digaos_header::{
    DEFAULT_DIGAOS_CONFIG_JSON, DIGAOS_SSOT_CONTRACT_HASH, DigaOsConfigSpec, DigaOsMmioRangeSpec,
    compute_digaos_contract_hash_for_raw, export_digaos_ssot_files, export_ts_digaos_module,
    export_ts_digaos_module_for_root, generate_digaos_ssot_header, generate_digaos_ssot_header_for,
    generate_digaos_ssot_tables, generate_digaos_ssot_tables_for, generate_ts_digaos_module,
    generate_ts_digaos_module_for, load_digaos_config_from_root, validate_digaos_config,
};
pub use events::*;
pub use fingerprint::{
    FingerprintCandidate, NorFingerprintReport, detect_diga_model_from_slice_safe,
    fingerprint_nor_or_firmware,
};
pub use pico_header::{
    DEV_SERIAL_NAK_BYTE, compute_pico_ssot_hash, export_pico_rsp_ssot_header,
    export_pico_ssot_files, generate_c11_ssot_header, generate_c11_ssot_tables,
    generate_pana_rsp_ssot_header,
};
pub use profiles_codegen::{
    export_python_profiles_types, export_ts_profiles_module, generate_python_profiles_types,
    generate_ts_profiles_module,
};
pub use ts_codegen::{export_ts_ssot_module, generate_ts_ssot_module};

/// Regenerates all deterministic multi-language SSOT projections (`C11`, `TypeScript`, `Python`, `JSON Schema`, `Ghidra`) under `root`.
/// When `root/profiles/` contains a relational v2 tree (`models/`, `socs/`, `soc_cores/`), verifies fail-closed that it matches the compiled built-in bundle before writing.
pub fn export_all_ssot_projections(root: &std::path::Path) -> anyhow::Result<()> {
    let profiles_dir = root.join("profiles");
    if profiles_dir.join("models").is_dir()
        || profiles_dir.join("socs").is_dir()
        || profiles_dir.join("soc_cores").is_dir()
    {
        let disk_bundle = registry::load_bundle_from_dir(&profiles_dir)?;
        if &disk_bundle != registry::HardwareProfileRegistry::builtin().bundle() {
            anyhow::bail!(
                "Stale compiled profiles bundle: '{}' on disk differs from built-in compiled SSOT bundle; rebuild panadiga-core/panadiga-cli before exporting.",
                profiles_dir.display()
            );
        }
    }
    export_pico_ssot_files(&root.join("firmware/picofw"))?;
    export_digaos_ssot_files(&root.join("firmware/digaos"), Some(root))?;
    export_ts_ssot_module(&root.join("apps/desktop/src/models/generated/ssot.ts"))?;
    export_ts_profiles_module(&root.join("apps/desktop/src/models/generated/profiles.ts"))?;
    export_ts_digaos_module_for_root(
        &root.join("apps/desktop/src/models/generated/digaos.ts"),
        Some(root),
    )?;
    export_python_profiles_types(&root.join("scripts/profiles_types.py"))?;
    export_schemas_to_dir(&root.join("profiles/schema"))?;
    crate::ghidra::export_all_ghidra_scripts(&root.join("tools/ghidra"))?;
    Ok(())
}
pub use registry::{
    AddressReloc, Authorization, AuthorizationMode, BoardProfile, BytePatchEntry, Capability,
    CapabilityGate, CapabilitySummary, ClaimAxis, ClaimEvidence, Denial, DerivedSector,
    DigadiagSpec, DigadiagTrustModel, EepromChipProfile, EvidenceSource, EvidenceTier,
    FirmwareTrainProfile, FlashChipProfile, FlashHwProtect, FlashJedecId, FlashRwBank,
    FlashSectorBank, FrmContainerSpec, HardwareProfileRegistry, LAB_OVERRIDE_DISCLAIMER_ACK,
    LabOverride, LoaderFingerprint, MANUAL_PROPOSALS_REL_DIR, MainBgoRetargetAnchors,
    MainBuildSpec, ManualClaimProposal, MediaFormatProfile, ModelClaims, ModelProfileManifest,
    NorLayoutProfile, NorRegion, NorRegionKind, NorRegionPolicy, OffsetRange, PanaRebuildRecipe,
    ProfilesBundle, ProgBgoRetargetSpec, PromoteClaimRequest, ProposalReviewReport,
    RegionSignature, RegistryValidationReport, ResolvedModelProfile, RuntimeFingerprint,
    SocCoreProfile, SocProfile, compute_file_sha256_hex, decode_base64, derive_sector_table,
    derived_geometry_label, encode_base64, export_schemas_to_dir, format_sa_range,
    generate_all_schemas, list_manual_proposals, promote_model_claim, review_manual_proposal,
    sector_of_offset, sector_range_for_aligned_span, verify_schemas_match_dir,
};
pub use spec::{
    BreakInModeSpecDto, DIGAOS_SHELL_COMMANDS_SSOT, FlashGeometrySpecDto, HardwareSsotSpecDto,
    HardwareThresholdsDto, MemoryRegionDto, P7501PinMappingDto, PICO_WIRE_FRAMES_SSOT,
    PicoCommandArgOptionDto, PicoCommandSpecDto, PicoUsbIdentityDto, build_hardware_ssot_spec,
};
