#![deny(unsafe_code)]

//! Pure functional loader and query engine for `profiles/forensic_atlas/` maps.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::re::symbol_index::{format_va_hex, parse_va_hex};

use super::types::{
    AtlasBitwisePattern, AtlasDocFunction, AtlasHeaderFooter, AtlasHexConstant,
    ForensicAtlasDocument, GhidraBinaryMapEntry, GhidraBinaryMapsBundle, GhidraMapQuery,
    GhidraMapQueryResponse,
};

/// Canonical directory containing Ghidra binary maps and Forensic Atlas JSON exports.
#[must_use]
pub fn forensic_atlas_dir(workspace_root: &Path) -> PathBuf {
    workspace_root.join("profiles").join("forensic_atlas")
}

/// Canonical path to `profiles/forensic_atlas/ghidra_binary_maps.json`.
#[must_use]
pub fn ghidra_maps_path(workspace_root: &Path) -> PathBuf {
    forensic_atlas_dir(workspace_root).join("ghidra_binary_maps.json")
}

/// Canonical path to `profiles/forensic_atlas/firmware_forensic_atlas.json`.
#[must_use]
pub fn forensic_atlas_path(workspace_root: &Path) -> PathBuf {
    forensic_atlas_dir(workspace_root).join("firmware_forensic_atlas.json")
}

/// Loads and deserializes `ghidra_binary_maps.json` from the workspace root.
pub fn load_ghidra_binary_maps(workspace_root: &Path) -> Result<GhidraBinaryMapsBundle> {
    let path = ghidra_maps_path(workspace_root);
    let raw = fs::read_to_string(&path)
        .with_context(|| format!("Reading Ghidra binary maps {}", path.display()))?;
    serde_json::from_str(&raw)
        .with_context(|| format!("Parsing Ghidra binary maps {}", path.display()))
}

/// Loads and deserializes `firmware_forensic_atlas.json` from the workspace root.
pub fn load_forensic_atlas(workspace_root: &Path) -> Result<ForensicAtlasDocument> {
    let path = forensic_atlas_path(workspace_root);
    let raw = fs::read_to_string(&path)
        .with_context(|| format!("Reading Forensic Atlas {}", path.display()))?;
    serde_json::from_str(&raw).with_context(|| format!("Parsing Forensic Atlas {}", path.display()))
}

/// Looks up one binary map entry by `program_id` or `unique_name`.
pub fn lookup_ghidra_map_program(
    workspace_root: &Path,
    program_id: &str,
) -> Result<GhidraBinaryMapEntry> {
    let key = program_id.trim();
    if key.is_empty() {
        bail!("Empty Ghidra map program_id");
    }
    let bundle = load_ghidra_binary_maps(workspace_root)?;
    bundle
        .entries
        .iter()
        .find(|e| e.program_id.eq_ignore_ascii_case(key) || e.unique_name.eq_ignore_ascii_case(key))
        .cloned()
        .with_context(|| format!("Ghidra binary map program '{key}' not found"))
}

fn contains_ci(haystack: &str, needle: &str) -> bool {
    haystack
        .to_ascii_lowercase()
        .contains(&needle.to_ascii_lowercase())
}

fn matches_entry(
    entry: &GhidraBinaryMapEntry,
    query: &GhidraMapQuery,
    target_va: Option<u64>,
) -> bool {
    let ok_program = query.program_id.as_deref().is_none_or(|p| {
        contains_ci(&entry.program_id, p.trim()) || contains_ci(&entry.unique_name, p.trim())
    });
    let ok_model = query
        .model_id
        .as_deref()
        .is_none_or(|m| entry.model_id.eq_ignore_ascii_case(m.trim()));
    let ok_train = query.train_id.as_deref().is_none_or(|t| {
        entry
            .firmware_train_id
            .as_deref()
            .is_some_and(|ft| ft.eq_ignore_ascii_case(t.trim()))
    });
    let ok_stage = query
        .stage_kind
        .as_deref()
        .is_none_or(|s| entry.stage_kind.eq_ignore_ascii_case(s.trim()));
    let ok_lang = query.language_id.as_deref().is_none_or(|l| {
        entry
            .language_id
            .as_deref()
            .is_some_and(|lang| contains_ci(lang, l.trim()))
    });
    let ok_sha = query.sha256_prefix.as_deref().is_none_or(|pfx| {
        entry
            .sha256
            .to_ascii_lowercase()
            .starts_with(&pfx.trim().to_ascii_lowercase())
    });
    let ok_exec = query
        .executable_only
        .is_none_or(|req| !req || entry.executable);
    let ok_zero = query
        .zero_undef_only
        .is_none_or(|req| !req || entry.gate_all_zero_undef);
    let ok_va = target_va.is_none_or(|va| {
        entry.executable && entry.va_span().is_some_and(|span| span.contains_addr(va))
    });
    let ok_search = query.search.as_deref().is_none_or(|q| {
        let needle = q.trim();
        contains_ci(&entry.program_id, needle)
            || contains_ci(&entry.unique_name, needle)
            || contains_ci(&entry.model_id, needle)
            || contains_ci(&entry.stage_kind, needle)
            || contains_ci(&entry.sha256, needle)
            || entry
                .firmware_train_id
                .as_deref()
                .is_some_and(|t| contains_ci(t, needle))
            || entry
                .language_id
                .as_deref()
                .is_some_and(|l| contains_ci(l, needle))
            || entry
                .non_executable_reason
                .as_deref()
                .is_some_and(|r| contains_ci(r, needle))
    });

    ok_program
        && ok_model
        && ok_train
        && ok_stage
        && ok_lang
        && ok_sha
        && ok_exec
        && ok_zero
        && ok_va
        && ok_search
}

struct AtlasMatches {
    headers: Vec<AtlasHeaderFooter>,
    hexes: Vec<AtlasHexConstant>,
    bitwise: Vec<AtlasBitwisePattern>,
    functions: Vec<AtlasDocFunction>,
    total_headers: usize,
    total_hexes: usize,
    total_bitwise: usize,
    total_functions: usize,
    truncated: bool,
}

fn truncate_with_total<T>(mut items: Vec<T>, limit: usize) -> (Vec<T>, usize) {
    let total = items.len();
    items.truncate(limit);
    (items, total)
}

fn filter_atlas_items(
    atlas: &ForensicAtlasDocument,
    query: &GhidraMapQuery,
    target_va_hex: Option<&str>,
    limit: usize,
) -> AtlasMatches {
    let needle = query
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let prog_filter = query
        .program_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if needle.is_none() && target_va_hex.is_none() && prog_filter.is_none() {
        return AtlasMatches {
            headers: Vec::new(),
            hexes: Vec::new(),
            bitwise: Vec::new(),
            functions: Vec::new(),
            total_headers: 0,
            total_hexes: 0,
            total_bitwise: 0,
            total_functions: 0,
            truncated: false,
        };
    }

    let match_term = |haystack: &str| -> bool {
        needle.is_some_and(|n| contains_ci(haystack, n))
            || target_va_hex.is_some_and(|va| contains_ci(haystack, va))
    };

    let (headers, total_headers) = truncate_with_total(
        atlas
            .headers_and_footers
            .iter()
            .filter(|h| match_term(&h.artifact) || match_term(&h.signature) || match_term(&h.notes))
            .cloned()
            .collect(),
        limit,
    );

    let (hexes, total_hexes) = truncate_with_total(
        atlas
            .hex_constants
            .iter()
            .filter(|x| {
                match_term(&x.hex)
                    || match_term(&x.category)
                    || x.sample_vas.iter().any(|v| match_term(v))
            })
            .cloned()
            .collect(),
        limit,
    );

    let (bitwise, total_bitwise) = truncate_with_total(
        atlas
            .bitwise_patterns
            .iter()
            .filter(|b| match_term(&b.pattern) || b.sample_vas.iter().any(|v| match_term(v)))
            .cloned()
            .collect(),
        limit,
    );

    let (functions, total_functions) = truncate_with_total(
        atlas
            .functions
            .iter()
            .filter(|f| {
                let prog_ok = prog_filter.is_none_or(|p| contains_ci(&f.program, p));
                let term_ok = if needle.is_some() || target_va_hex.is_some() {
                    match_term(&f.va)
                        || match_term(&f.name)
                        || match_term(&f.alias)
                        || match_term(&f.program)
                        || f.hex_constants.iter().any(|h| match_term(h))
                } else {
                    true
                };
                prog_ok && term_ok
            })
            .cloned()
            .collect(),
        limit,
    );

    let truncated = headers.len() < total_headers
        || hexes.len() < total_hexes
        || bitwise.len() < total_bitwise
        || functions.len() < total_functions;

    AtlasMatches {
        headers,
        hexes,
        bitwise,
        functions,
        total_headers,
        total_hexes,
        total_bitwise,
        total_functions,
        truncated,
    }
}

/// Queries `ghidra_binary_maps.json` and optionally `firmware_forensic_atlas.json` deterministically.
pub fn query_ghidra_maps(
    workspace_root: &Path,
    query: &GhidraMapQuery,
) -> Result<GhidraMapQueryResponse> {
    let bundle = load_ghidra_binary_maps(workspace_root)?;
    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let parsed_va = query
        .va
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(parse_va_hex)
        .transpose()?;
    let target_va_u64 = parsed_va.map(u64::from);
    let target_va_hex = parsed_va.map(format_va_hex);

    let matched: Vec<GhidraBinaryMapEntry> = bundle
        .entries
        .iter()
        .filter(|e| matches_entry(e, query, target_va_u64))
        .cloned()
        .collect();
    let matched_count = matched.len();
    let entries: Vec<GhidraBinaryMapEntry> = matched.into_iter().take(limit).collect();

    let atlas_opt = if query.include_atlas && forensic_atlas_path(workspace_root).is_file() {
        Some(load_forensic_atlas(workspace_root)?)
    } else {
        None
    };

    let atlas_matches = atlas_opt
        .as_ref()
        .map(|doc| filter_atlas_items(doc, query, target_va_hex.as_deref(), limit));

    Ok(GhidraMapQueryResponse {
        schema_version: bundle.schema_version,
        total_catalog_binaries: bundle.total_catalog_binaries,
        analyzed_executable_programs: bundle.analyzed_executable_programs,
        mn103s_zero_undef_programs: bundle.mn103s_zero_undef_programs,
        non_executable_or_container_count: bundle.non_executable_or_container_count,
        matched_count,
        returned_count: entries.len(),
        bundle_sha256: bundle.bundle_sha256,
        entries,
        atlas_summary: atlas_opt.as_ref().map(|a| a.summary.clone()),
        atlas_sha256: atlas_opt.map(|a| a.atlas_sha256),
        atlas_truncated: atlas_matches.as_ref().is_some_and(|m| m.truncated),
        total_matching_headers: atlas_matches.as_ref().map_or(0, |m| m.total_headers),
        total_matching_hex_constants: atlas_matches.as_ref().map_or(0, |m| m.total_hexes),
        total_matching_bitwise_patterns: atlas_matches.as_ref().map_or(0, |m| m.total_bitwise),
        total_matching_doc_functions: atlas_matches.as_ref().map_or(0, |m| m.total_functions),
        matching_headers: atlas_matches
            .as_ref()
            .map_or_else(Vec::new, |m| m.headers.clone()),
        matching_hex_constants: atlas_matches
            .as_ref()
            .map_or_else(Vec::new, |m| m.hexes.clone()),
        matching_bitwise_patterns: atlas_matches
            .as_ref()
            .map_or_else(Vec::new, |m| m.bitwise.clone()),
        matching_doc_functions: atlas_matches
            .as_ref()
            .map_or_else(Vec::new, |m| m.functions.clone()),
    })
}
