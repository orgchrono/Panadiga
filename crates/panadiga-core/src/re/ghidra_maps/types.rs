#![deny(unsafe_code)]

//! Typed schemas and `u64` interval queries for Ghidra binary maps & the Forensic Atlas.

use panadiga_profiles::AddrSpan;
use serde::{Deserialize, Serialize};

use crate::re::symbol_index::parse_va_hex;

/// Top-level checked-in catalog exported at `profiles/forensic_atlas/ghidra_binary_maps.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GhidraBinaryMapsBundle {
    pub schema_version: String,
    pub total_catalog_binaries: usize,
    pub analyzed_executable_programs: usize,
    pub mn103s_zero_undef_programs: usize,
    pub non_executable_or_container_count: usize,
    pub entries: Vec<GhidraBinaryMapEntry>,
    pub bundle_sha256: String,
}

/// One analyzed executable or classified container binary in `ghidra_binary_maps.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GhidraBinaryMapEntry {
    pub program_id: String,
    pub unique_name: String,
    pub sha256: String,
    pub model_id: String,
    #[serde(default)]
    pub firmware_train_id: Option<String>,
    pub stage_kind: String,
    #[serde(default)]
    pub language_id: Option<String>,
    pub base_va_hex: String,
    pub size_bytes: u64,
    pub executable: bool,
    pub instructions: u64,
    pub functions: u64,
    pub decompiled_functions: u64,
    pub undefined_code_bytes: u64,
    pub mn_todo_in_functions: u64,
    pub bad_instruction_bookmarks: u64,
    pub gate_all_zero_undef: bool,
    #[serde(default)]
    pub non_executable_reason: Option<String>,
    #[serde(default)]
    pub capabilities: serde_json::Value,
}

impl GhidraBinaryMapEntry {
    /// Returns the half-open `u64` virtual address span `[base_va, base_va + size_bytes)`.
    #[must_use]
    pub fn va_span(&self) -> Option<AddrSpan> {
        let lo = u64::from(parse_va_hex(&self.base_va_hex).ok()?);
        let hi = lo.checked_add(self.size_bytes)?;
        AddrSpan::from_range(lo, hi)
    }
}

/// Summary counters inside `profiles/forensic_atlas/firmware_forensic_atlas.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ForensicAtlasSummary {
    pub mn103s_zero_undef_programs: usize,
    pub fleet_analyzed_programs: usize,
    pub fleet_total_instructions: u64,
    pub fleet_total_functions: u64,
    pub doc_functions_indexed: usize,
    pub symbol_index_files: usize,
    pub hex_constants_indexed: usize,
    pub bitwise_patterns_indexed: usize,
    pub headers_and_footers_indexed: usize,
    pub traps_indexed: usize,
}

/// Header, footer, or magic signature entry indexed in `firmware_forensic_atlas.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtlasHeaderFooter {
    pub artifact: String,
    pub kind: String,
    pub signature: String,
    pub notes: String,
}

/// Cataloged hexadecimal constant / MMIO register with caller sample VAs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtlasHexConstant {
    pub hex: String,
    pub category: String,
    pub function_count: usize,
    #[serde(default)]
    pub sample_vas: Vec<String>,
}

/// Cataloged bitwise mask/shift pattern with caller sample VAs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtlasBitwisePattern {
    pub pattern: String,
    pub occurrence_count: usize,
    #[serde(default)]
    pub sample_vas: Vec<String>,
}

/// Curated disassembled function signature & xrefs from `docs/pseudocode/raw/doc_*.txt`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtlasDocFunction {
    pub program: String,
    pub source_file: String,
    pub va: String,
    pub name: String,
    pub alias: String,
    pub size_bytes: u64,
    #[serde(default)]
    pub callers: Vec<String>,
    #[serde(default)]
    pub callees: Vec<String>,
    #[serde(default)]
    pub hex_constants: Vec<String>,
    #[serde(default)]
    pub bitwise_ops: Vec<String>,
}

/// Full checked-in forensic atlas (`profiles/forensic_atlas/firmware_forensic_atlas.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForensicAtlasDocument {
    pub schema_version: u32,
    pub summary: ForensicAtlasSummary,
    #[serde(default)]
    pub headers_and_footers: Vec<AtlasHeaderFooter>,
    #[serde(default)]
    pub hex_constants: Vec<AtlasHexConstant>,
    #[serde(default)]
    pub bitwise_patterns: Vec<AtlasBitwisePattern>,
    #[serde(default)]
    pub functions: Vec<AtlasDocFunction>,
    #[serde(default)]
    pub atlas_sha256: String,
}

/// Declarative filter parameters for querying Ghidra maps and the Forensic Atlas.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GhidraMapQuery {
    pub program_id: Option<String>,
    pub model_id: Option<String>,
    pub train_id: Option<String>,
    pub stage_kind: Option<String>,
    pub language_id: Option<String>,
    pub sha256_prefix: Option<String>,
    pub va: Option<String>,
    pub search: Option<String>,
    pub executable_only: Option<bool>,
    pub zero_undef_only: Option<bool>,
    #[serde(default)]
    pub include_atlas: bool,
    pub limit: Option<usize>,
}

/// Structured query response suitable for CLI, RAG callers, and MCP JSON output.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GhidraMapQueryResponse {
    pub schema_version: String,
    pub total_catalog_binaries: usize,
    pub analyzed_executable_programs: usize,
    pub mn103s_zero_undef_programs: usize,
    pub non_executable_or_container_count: usize,
    pub matched_count: usize,
    pub returned_count: usize,
    pub bundle_sha256: String,
    pub entries: Vec<GhidraBinaryMapEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub atlas_summary: Option<ForensicAtlasSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub atlas_sha256: Option<String>,
    #[serde(default)]
    pub atlas_truncated: bool,
    #[serde(default)]
    pub total_matching_headers: usize,
    #[serde(default)]
    pub total_matching_hex_constants: usize,
    #[serde(default)]
    pub total_matching_bitwise_patterns: usize,
    #[serde(default)]
    pub total_matching_doc_functions: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub matching_headers: Vec<AtlasHeaderFooter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub matching_hex_constants: Vec<AtlasHexConstant>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub matching_bitwise_patterns: Vec<AtlasBitwisePattern>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub matching_doc_functions: Vec<AtlasDocFunction>,
}
