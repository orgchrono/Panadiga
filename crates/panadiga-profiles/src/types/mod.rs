#![deny(unsafe_code)]

//! Domain types for normalized hardware, firmware train, NOR layout, and policy-gated models.

pub mod board;
pub mod digaos;
pub mod eeprom;
pub mod evidence;
pub mod flash;
pub mod forensic_maps;
pub mod layout;
pub mod media;
pub mod model;
pub mod patch_specs;
pub mod soc;
pub mod train;

pub use crate::i18n::{TrapCatalog, TrapRecord};
pub use board::BoardProfile;
pub use digaos::{
    DigaOsConfigSpec, DigaOsMenuItemSpec, DigaOsMenuSpec, DigaOsMmioRangeSpec,
    DigaOsPowerProfileSpec, DigaOsSocTargetSpec, DigaOsThemeSpec,
};
pub use eeprom::{EepromChipProfile, EepromFunction};
pub use evidence::{
    Authorization, AuthorizationMode, Capability, ClaimEvidence, Denial, EvidenceSource,
    EvidenceTier, LAB_OVERRIDE_DISCLAIMER_ACK, LabOverride, RuntimeFingerprint,
};
pub use flash::{FlashChipProfile, FlashHwProtect, FlashJedecId, FlashRwBank, FlashSectorBank};
pub use forensic_maps::{
    FirmwareSymbolIndex, ForensicAtlasBitwisePattern, ForensicAtlasBundle,
    ForensicAtlasDestructiveSymbolRef, ForensicAtlasDocFunction, ForensicAtlasHeaderFooter,
    ForensicAtlasHexConst, ForensicAtlasProgramRef, ForensicAtlasSummary,
    ForensicAtlasSymbolDigest, FunctionSymbolEntry, GhidraBinaryCapabilityAnchors,
    GhidraBinaryMapEntry, GhidraFleetBinaryMapBundle, SymbolAbiDetail, SymbolSideEffect,
};
pub use layout::{NorLayoutProfile, NorRegion, NorRegionKind, NorRegionPolicy, RegionSignature};
pub use media::MediaFormatProfile;
pub use model::{
    CapabilitySummary, ClaimAxis, ModelClaims, ModelProfileManifest, ProfilesBundle,
    RegistryValidationReport, ResolvedModelProfile,
};
pub use patch_specs::{
    BinaryPatchSiteSpec, HddAutobootSpec, HddAutobootSymbolsSpec, MainBgoRetargetAnchors,
    MainBuildSpec, NorFromSdTrapBypassSpec, NorLoaderSataBridgeResetSpec, ProgBgoUnbrickSpec,
    SataBridgeResetSpec,
};
pub use soc::{BusWindow, SocCoreProfile, SocProfile};
pub use train::{
    AddressReloc, AvddVerifiedMmioMapSpec, BytePatchEntry, DigadiagSpec, DigadiagTrustModel,
    FirmwareTrainProfile, FrmContainerSpec, LoaderFingerprint, NorCryptoAnchorsSpec, OffsetRange,
    PanaDvdSourceSlot, PanaRebuildRecipe, ProgBgoNativeSpec, ProgBgoRetargetSpec,
};
