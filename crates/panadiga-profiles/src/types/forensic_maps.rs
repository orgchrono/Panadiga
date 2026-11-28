#![deny(unsafe_code)]

//! Schema-driven SSOT types for Ghidra binary maps, Firmware Symbol Dictionaries,
//! and the Auto-Updating Forensic Atlas (`profiles/forensic_atlas/`, `profiles/symbols/`).

use std::str::FromStr;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Side-effect classification used by MCP/RAG safety gates to block unattended destructive calls.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SymbolSideEffect {
    ReadOnly,
    WritesNorBgo,
    WritesHdd,
    WritesNvram,
    WritesMmio,
    Unknown,
}

impl SymbolSideEffect {
    /// Returns `true` when calling the function mutates persistent flash/NVRAM/HDD state.
    #[must_use]
    pub const fn is_destructive(self) -> bool {
        matches!(
            self,
            Self::WritesNorBgo | Self::WritesHdd | Self::WritesNvram
        )
    }

    /// Canonical snake_case string token matching JSON serialization.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ReadOnly => "read_only",
            Self::WritesNorBgo => "writes_nor_bgo",
            Self::WritesHdd => "writes_hdd",
            Self::WritesNvram => "writes_nvram",
            Self::WritesMmio => "writes_mmio",
            Self::Unknown => "unknown",
        }
    }
}

impl FromStr for SymbolSideEffect {
    type Err = anyhow::Error;

    fn from_str(raw: &str) -> anyhow::Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "read_only" => Ok(Self::ReadOnly),
            "writes_nor_bgo" => Ok(Self::WritesNorBgo),
            "writes_hdd" => Ok(Self::WritesHdd),
            "writes_nvram" => Ok(Self::WritesNvram),
            "writes_mmio" => Ok(Self::WritesMmio),
            "unknown" => Ok(Self::Unknown),
            other => anyhow::bail!(
                "Invalid side_effect '{other}': expected read_only, writes_nor_bgo, writes_hdd, writes_nvram, writes_mmio, or unknown"
            ),
        }
    }
}

/// Structured MN103S/multi-ISA register and stack calling convention breakdown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SymbolAbiDetail {
    pub params: Vec<String>,
    pub saved_regs: Vec<String>,
    pub frame_bytes: Option<u8>,
}

/// Single deterministic symbol record emitted into `profiles/symbols/<train>/<module>.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FunctionSymbolEntry {
    pub va: String,
    pub end_va: String,
    pub name: String,
    pub abi: String,
    pub abi_detail: SymbolAbiDetail,
    pub ret: String,
    pub callers: Vec<String>,
    pub callees: Vec<String>,
    pub string_xrefs: Vec<String>,
    pub mmio_xrefs: Vec<String>,
    pub side_effects: SymbolSideEffect,
    pub side_effect_reasons: Vec<String>,
    pub evidence_tier: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// Root JSON artifact checked into `profiles/symbols/<firmware_train_id>/<module>.json` and served by MCP/RAG.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FirmwareSymbolIndex {
    pub schema_version: u32,
    pub firmware_train_id: String,
    pub module: String,
    pub sha256: String,
    pub base_va: String,
    pub size_bytes: usize,
    pub function_count: usize,
    pub destructive_function_count: usize,
    pub functions: Vec<FunctionSymbolEntry>,
}

/// Extracted binary capability virtual addresses paired with a Ghidra-mapped firmware image.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GhidraBinaryCapabilityAnchors {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bgo_layout_table_va: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bgo_partition_base: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panamon1_slack_va: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cli_table_va: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cli_command_count: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region_devinfo_va: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sata_reset_wait_va: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub feistel_sbox_vas: Vec<String>,
}

/// Complete Ghidra mapping metadata for a single cataloged firmware stage or non-executable image.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GhidraBinaryMapEntry {
    pub program_id: String,
    pub unique_name: String,
    pub sha256: String,
    pub model_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub firmware_train_id: Option<String>,
    pub stage_kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language_id: Option<String>,
    pub base_va_hex: String,
    pub size_bytes: u64,
    pub executable: bool,
    pub instructions: u64,
    pub functions: usize,
    pub decompiled_functions: usize,
    pub undefined_code_bytes: usize,
    pub mn_todo_in_functions: usize,
    pub bad_instruction_bookmarks: usize,
    pub gate_all_zero_undef: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub non_executable_reason: Option<String>,
    #[serde(default)]
    pub capabilities: GhidraBinaryCapabilityAnchors,
}

/// Schema-validated catalog of every Ghidra-analyzed and non-executable binary in the fleet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GhidraFleetBinaryMapBundle {
    pub schema_version: String,
    pub bundle_sha256: String,
    pub total_catalog_binaries: usize,
    pub analyzed_executable_programs: usize,
    pub mn103s_zero_undef_programs: usize,
    pub non_executable_or_container_count: usize,
    pub entries: Vec<GhidraBinaryMapEntry>,
}

/// Summary counters in `profiles/forensic_atlas/firmware_forensic_atlas.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ForensicAtlasSummary {
    pub mn103s_zero_undef_programs: usize,
    pub fleet_analyzed_programs: usize,
    pub fleet_total_instructions: u64,
    pub fleet_total_functions: usize,
    pub doc_functions_indexed: usize,
    pub symbol_index_files: usize,
    pub hex_constants_indexed: usize,
    pub bitwise_patterns_indexed: usize,
    pub headers_and_footers_indexed: usize,
    pub traps_indexed: usize,
}

/// Audited Ghidra fleet program reference stored inside the Forensic Atlas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ForensicAtlasProgramRef {
    pub program: String,
    pub model_id: String,
    pub stage_kind: String,
    pub sha256: String,
}

/// Header/footer/signature artifact cataloged in `firmware_forensic_atlas.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ForensicAtlasHeaderFooter {
    pub artifact: String,
    pub kind: String,
    pub signature: String,
    pub notes: String,
}

/// Hex constant bus classification and caller VAs in `firmware_forensic_atlas.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ForensicAtlasHexConst {
    pub hex: String,
    pub category: String,
    pub function_count: usize,
    pub sample_vas: Vec<String>,
}

/// Bitwise mask expression cataloged across decompiled pseudocode captures.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ForensicAtlasBitwisePattern {
    pub pattern: String,
    pub occurrence_count: usize,
    pub sample_vas: Vec<String>,
}

/// Destructive symbol digest embedded in [`ForensicAtlasSymbolDigest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ForensicAtlasDestructiveSymbolRef {
    pub va: String,
    pub name: String,
    pub side_effects: SymbolSideEffect,
    pub callers: Vec<String>,
}

/// Compact summary of one checked-in `profiles/symbols/<train>/<module>.json` file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ForensicAtlasSymbolDigest {
    pub train_id: String,
    pub module: String,
    pub base_va: String,
    pub total_functions: usize,
    pub curated_destructive: Vec<ForensicAtlasDestructiveSymbolRef>,
}

/// Curated disassembled function metadata parsed from `docs/pseudocode/raw/doc_*.txt`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ForensicAtlasDocFunction {
    pub program: String,
    pub source_file: String,
    pub va: String,
    pub name: String,
    pub alias: String,
    pub size_bytes: usize,
    pub callers: Vec<String>,
    pub callees: Vec<String>,
    pub hex_constants: Vec<String>,
    pub bitwise_ops: Vec<String>,
}

/// Complete schema-validated `profiles/forensic_atlas/firmware_forensic_atlas.json` contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ForensicAtlasBundle {
    pub schema_version: u32,
    pub summary: ForensicAtlasSummary,
    pub fleet_programs: Vec<ForensicAtlasProgramRef>,
    pub headers_and_footers: Vec<ForensicAtlasHeaderFooter>,
    pub hex_constants: Vec<ForensicAtlasHexConst>,
    pub bitwise_patterns: Vec<ForensicAtlasBitwisePattern>,
    pub symbol_indexes: Vec<ForensicAtlasSymbolDigest>,
    pub functions: Vec<ForensicAtlasDocFunction>,
    pub atlas_sha256: String,
}
