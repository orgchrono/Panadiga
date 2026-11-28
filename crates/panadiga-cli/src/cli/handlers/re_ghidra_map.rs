#![deny(unsafe_code)]

//! CLI handler for `panadiga re ghidra-map`.

use std::path::Path;

use anyhow::Result;
use panadiga_core::constants::resolve_workspace_root;
use panadiga_core::log_println;
use panadiga_core::re::ghidra_maps::{GhidraMapQuery, query_ghidra_maps};

use super::unbrick::render::emit_json_if_requested;

/// Queries `profiles/forensic_atlas/ghidra_binary_maps.json` and optionally `firmware_forensic_atlas.json`.
#[allow(clippy::too_many_arguments)]
pub fn handle_re_ghidra_map(
    program_id: Option<&str>,
    model_id: Option<&str>,
    train_id: Option<&str>,
    stage_kind: Option<&str>,
    va: Option<&str>,
    search: Option<&str>,
    executable_only: bool,
    include_atlas: bool,
    limit: usize,
    json: Option<&Path>,
) -> Result<()> {
    let root = resolve_workspace_root();
    let query = GhidraMapQuery {
        program_id: program_id.map(str::to_string),
        model_id: model_id.map(str::to_string),
        train_id: train_id.map(str::to_string),
        stage_kind: stage_kind.map(str::to_string),
        language_id: None,
        sha256_prefix: None,
        va: va.map(str::to_string),
        search: search.map(str::to_string),
        executable_only: executable_only.then_some(true),
        zero_undef_only: None,
        include_atlas,
        limit: Some(limit),
    };
    let response = query_ghidra_maps(&root, &query)?;

    if json.is_none() {
        log_println!(
            "=== GHIDRA BINARY MAPS ({} total | {} analyzed | {} MN103S zero-undef | {} matched) ===",
            response.total_catalog_binaries,
            response.analyzed_executable_programs,
            response.mn103s_zero_undef_programs,
            response.matched_count
        );
        for entry in &response.entries {
            log_println!(
                "  - {} [{}] model={} train={} base={} size={}B zero_undef={}",
                entry.program_id,
                entry.stage_kind,
                entry.model_id,
                entry.firmware_train_id.as_deref().unwrap_or("-"),
                entry.base_va_hex,
                entry.size_bytes,
                entry.gate_all_zero_undef
            );
        }
    }
    emit_json_if_requested(&response, json)
}
