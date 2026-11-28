#![deny(unsafe_code)]

//! Schema-driven validation of `profiles/traps/`, `profiles/forensic_atlas/`, and `profiles/symbols/`.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};

use crate::hex_serde::parse_prefixed_u64;
use crate::i18n::TrapCatalog;
use crate::span::AddrSpan;
use crate::types::{
    FirmwareSymbolIndex, ForensicAtlasBundle, GhidraFleetBinaryMapBundle, ProfilesBundle,
};
use crate::validate::check_hex_digest;

fn parse_u64_hex_va(raw: &str, owner: &str) -> Result<u64> {
    parse_prefixed_u64(raw).map_err(|e| anyhow::anyhow!("{owner}: invalid address '{raw}': {e}"))
}

fn validate_traps_file(path: &Path) -> Result<()> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("Reading trap catalog {}", path.display()))?;
    let catalog: TrapCatalog = serde_json::from_str(&raw)
        .with_context(|| format!("Parsing trap catalog {}", path.display()))?;
    if catalog.schema_version == 0 || catalog.traps.is_empty() {
        bail!(
            "{} must define schema_version >= 1 and non-empty traps",
            path.display()
        );
    }
    let mut ids = HashSet::new();
    for t in &catalog.traps {
        if t.id.trim().is_empty() || !ids.insert(t.id.as_str()) {
            bail!("{}: duplicate or empty trap id '{}'", path.display(), t.id);
        }
        if t.wrong_assumption.trim().is_empty() || t.verified_ground_truth.trim().is_empty() {
            bail!(
                "{}: trap '{}' missing ground truth description",
                path.display(),
                t.id
            );
        }
    }
    Ok(())
}

fn validate_atlas_file(path: &Path) -> Result<()> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("Reading forensic atlas {}", path.display()))?;
    let atlas: ForensicAtlasBundle = serde_json::from_str(&raw)
        .with_context(|| format!("Parsing forensic atlas {}", path.display()))?;
    if !check_hex_digest(Some(atlas.atlas_sha256.as_str())) {
        bail!(
            "{}: invalid atlas_sha256 '{}'",
            path.display(),
            atlas.atlas_sha256
        );
    }
    if atlas.summary.fleet_analyzed_programs != atlas.fleet_programs.len() {
        bail!(
            "{}: summary.fleet_analyzed_programs ({}) != fleet_programs.len() ({})",
            path.display(),
            atlas.summary.fleet_analyzed_programs,
            atlas.fleet_programs.len()
        );
    }
    for f in &atlas.functions {
        parse_u64_hex_va(&f.va, &format!("atlas function '{}'", f.name))?;
    }
    Ok(())
}

fn validate_binary_maps_file(path: &Path, bundle: &ProfilesBundle) -> Result<()> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("Reading Ghidra binary maps {}", path.display()))?;
    let maps: GhidraFleetBinaryMapBundle = serde_json::from_str(&raw)
        .with_context(|| format!("Parsing Ghidra binary maps {}", path.display()))?;
    if maps.schema_version.trim().is_empty() {
        bail!("{}: schema_version cannot be empty", path.display());
    }
    if !check_hex_digest(Some(maps.bundle_sha256.as_str())) {
        bail!(
            "{}: invalid bundle_sha256 '{}'",
            path.display(),
            maps.bundle_sha256
        );
    }
    if maps.entries.len() != maps.total_catalog_binaries {
        bail!(
            "{}: total_catalog_binaries ({}) != entries.len() ({})",
            path.display(),
            maps.total_catalog_binaries,
            maps.entries.len()
        );
    }
    let mut seen_shas = HashSet::new();
    let mut seen_ids = HashSet::new();
    let mut exec_count = 0usize;
    let mut mn_clean_count = 0usize;
    let mut non_exec_count = 0usize;
    for entry in &maps.entries {
        if entry.program_id.trim().is_empty() || !seen_ids.insert(entry.program_id.as_str()) {
            bail!(
                "{}: invalid or duplicate program_id '{}'",
                path.display(),
                entry.program_id
            );
        }
        if !check_hex_digest(Some(entry.sha256.as_str())) {
            bail!(
                "{}: '{}' has invalid sha256",
                path.display(),
                entry.program_id
            );
        }
        if !seen_shas.insert(entry.sha256.as_str()) {
            bail!(
                "{}: duplicate binary sha256 '{}'",
                path.display(),
                entry.sha256
            );
        }
        if let Some(train_ref) = &entry.firmware_train_id
            && !bundle.firmware_trains.contains_key(train_ref)
        {
            bail!(
                "{}: '{}' references unknown firmware_train_id '{train_ref}'",
                path.display(),
                entry.program_id
            );
        }
        parse_u64_hex_va(&entry.base_va_hex, &entry.program_id)?;
        if entry.executable {
            exec_count += 1;
            if entry
                .language_id
                .as_deref()
                .is_some_and(|l| l.starts_with("mn10300"))
                && entry.gate_all_zero_undef
            {
                if entry.undefined_code_bytes != 0
                    || entry.mn_todo_in_functions != 0
                    || entry.bad_instruction_bookmarks != 0
                {
                    bail!(
                        "{}: '{}' claims gate_all_zero_undef=true with non-zero undef/todo/bad bookmarks",
                        path.display(),
                        entry.program_id
                    );
                }
                mn_clean_count += 1;
            }
        } else {
            non_exec_count += 1;
            if entry
                .non_executable_reason
                .as_deref()
                .is_none_or(|s| s.trim().is_empty())
            {
                bail!(
                    "{}: non-executable '{}' must explain non_executable_reason",
                    path.display(),
                    entry.program_id
                );
            }
        }
    }
    if exec_count != maps.analyzed_executable_programs
        || mn_clean_count != maps.mn103s_zero_undef_programs
        || non_exec_count != maps.non_executable_or_container_count
    {
        bail!(
            "{}: summary counts do not match entry aggregates",
            path.display()
        );
    }
    Ok(())
}

fn validate_symbol_index_file(path: &Path, bundle: &ProfilesBundle) -> Result<()> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("Reading symbol dictionary {}", path.display()))?;
    let idx: FirmwareSymbolIndex = serde_json::from_str(&raw)
        .with_context(|| format!("Parsing symbol dictionary {}", path.display()))?;
    if idx.schema_version == 0 {
        bail!("{}: schema_version must be >= 1", path.display());
    }
    if !bundle.firmware_trains.contains_key(&idx.firmware_train_id) {
        bail!(
            "{}: unknown firmware_train_id '{}'",
            path.display(),
            idx.firmware_train_id
        );
    }
    if !check_hex_digest(Some(idx.sha256.as_str())) {
        bail!("{}: invalid sha256 '{}'", path.display(), idx.sha256);
    }
    parse_u64_hex_va(&idx.base_va, &path.display().to_string())?;
    if idx.function_count != idx.functions.len() {
        bail!(
            "{}: function_count ({}) != functions.len() ({})",
            path.display(),
            idx.function_count,
            idx.functions.len()
        );
    }
    let destructive_actual = idx
        .functions
        .iter()
        .filter(|f| f.side_effects.is_destructive())
        .count();
    if destructive_actual != idx.destructive_function_count {
        bail!(
            "{}: destructive_function_count ({}) != computed ({destructive_actual})",
            path.display(),
            idx.destructive_function_count
        );
    }
    for func in &idx.functions {
        let va = parse_u64_hex_va(&func.va, &func.name)?;
        let end_va = parse_u64_hex_va(&func.end_va, &func.name)?;
        if AddrSpan::from_range(va, end_va).is_none() {
            bail!(
                "{}: function '{}' has va 0x{va:X} > end_va 0x{end_va:X}",
                path.display(),
                func.name
            );
        }
    }
    Ok(())
}

/// Validates schema-driven artifacts under `profiles/traps`, `profiles/forensic_atlas`, and `profiles/symbols`.
pub(crate) fn validate_forensic_maps_dir(root: &Path, bundle: &ProfilesBundle) -> Result<()> {
    let traps_path = root.join("traps").join("geometry_and_binary_traps.json");
    if traps_path.is_file() {
        validate_traps_file(&traps_path)?;
    }

    let atlas_path = root
        .join("forensic_atlas")
        .join("firmware_forensic_atlas.json");
    if atlas_path.is_file() {
        validate_atlas_file(&atlas_path)?;
    }

    let maps_path = root.join("forensic_atlas").join("ghidra_binary_maps.json");
    if maps_path.is_file() {
        validate_binary_maps_file(&maps_path, bundle)?;
    }

    let symbols_dir = root.join("symbols");
    if symbols_dir.is_dir() {
        let mut train_dirs: Vec<_> = fs::read_dir(&symbols_dir)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        train_dirs.sort();
        for tdir in train_dirs {
            let mut sym_files: Vec<_> = fs::read_dir(&tdir)?
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("json"))
                .collect();
            sym_files.sort();
            for sf in sym_files {
                validate_symbol_index_file(&sf, bundle)?;
            }
        }
    }
    Ok(())
}
