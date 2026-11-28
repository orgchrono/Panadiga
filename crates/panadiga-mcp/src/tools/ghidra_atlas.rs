//! MCP tool handler for `panadiga_ghidra_atlas` (binary maps & Forensic Atlas queries).

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use panadiga_core::re::ghidra_maps::{
    GhidraMapQuery, load_forensic_atlas, load_ghidra_binary_maps, query_ghidra_maps,
};
use serde_json::{Value, json};

use crate::workspace::{optional_non_empty_str, require_non_empty_str};

fn resolve_atlas_workspace(workspace_root: &Path) -> std::path::PathBuf {
    if workspace_root
        .join("profiles")
        .join("forensic_atlas")
        .is_dir()
    {
        workspace_root.to_path_buf()
    } else {
        crate::workspace::resolve_workspace_root()
    }
}

fn handle_summary(effective_root: &Path) -> Result<Value> {
    let bundle = load_ghidra_binary_maps(effective_root)?;
    let atlas = load_forensic_atlas(effective_root)?;
    let stage_counts =
        bundle
            .entries
            .iter()
            .fold(BTreeMap::<String, usize>::new(), |mut acc, entry| {
                *acc.entry(entry.stage_kind.clone()).or_insert(0) += 1;
                acc
            });
    let language_counts = bundle
        .entries
        .iter()
        .filter_map(|entry| entry.language_id.as_ref())
        .fold(BTreeMap::<String, usize>::new(), |mut acc, lang| {
            *acc.entry(lang.clone()).or_insert(0) += 1;
            acc
        });

    Ok(json!({
        "action": "summary",
        "total_catalog_binaries": bundle.total_catalog_binaries,
        "analyzed_executable_programs": bundle.analyzed_executable_programs,
        "mn103s_zero_undef_programs": bundle.mn103s_zero_undef_programs,
        "non_executable_or_container_count": bundle.non_executable_or_container_count,
        "bundle_sha256": bundle.bundle_sha256,
        "stage_counts": stage_counts,
        "language_counts": language_counts,
        "atlas_summary": atlas.summary,
        "atlas_sha256": atlas.atlas_sha256,
    }))
}

fn build_query(args: &Value, include_atlas_default: bool) -> GhidraMapQuery {
    let limit = args
        .get("limit")
        .and_then(|v| v.as_u64())
        .map(|n| n.clamp(1, 200) as usize);
    GhidraMapQuery {
        program_id: optional_non_empty_str(args, "program_id").map(str::to_string),
        model_id: optional_non_empty_str(args, "model_id").map(str::to_string),
        train_id: optional_non_empty_str(args, "train_id").map(str::to_string),
        stage_kind: optional_non_empty_str(args, "stage_kind").map(str::to_string),
        language_id: optional_non_empty_str(args, "language_id").map(str::to_string),
        sha256_prefix: optional_non_empty_str(args, "sha256_prefix").map(str::to_string),
        va: optional_non_empty_str(args, "va").map(str::to_string),
        search: optional_non_empty_str(args, "search").map(str::to_string),
        executable_only: args.get("executable_only").and_then(|v| v.as_bool()),
        zero_undef_only: args.get("zero_undef_only").and_then(|v| v.as_bool()),
        include_atlas: args
            .get("include_atlas")
            .and_then(|v| v.as_bool())
            .unwrap_or(include_atlas_default),
        limit,
    }
}

/// Executes read-only `panadiga_ghidra_atlas` queries across `82` binary maps and `firmware_forensic_atlas.json`.
pub fn handle_ghidra_atlas(args: &Value, workspace_root: &Path) -> Result<Value> {
    let effective_root = resolve_atlas_workspace(workspace_root);
    let action = optional_non_empty_str(args, "action").unwrap_or("query_programs");
    match action {
        "summary" => handle_summary(&effective_root),
        "lookup_va" => {
            let _ = require_non_empty_str(args, "va")?;
            let resp = query_ghidra_maps(&effective_root, &build_query(args, true))?;
            Ok(serde_json::to_value(resp)?)
        }
        "query_atlas" => {
            let resp = query_ghidra_maps(&effective_root, &build_query(args, true))?;
            Ok(serde_json::to_value(resp)?)
        }
        "query_programs" => {
            let has_text = optional_non_empty_str(args, "search").is_some()
                || optional_non_empty_str(args, "va").is_some();
            let resp = query_ghidra_maps(&effective_root, &build_query(args, has_text))?;
            Ok(serde_json::to_value(resp)?)
        }
        other => anyhow::bail!(
            "Unsupported panadiga_ghidra_atlas action '{other}' (expected summary, query_programs, lookup_va, query_atlas)"
        ),
    }
}
