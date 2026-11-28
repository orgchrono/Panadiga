//! Compact SSOT indexer for `profiles/traps/` and `profiles/forensic_atlas/` summaries.
//!
//! Enables sub-millisecond Zero-Error RAG retrieval over geometry traps, hex/MMIO catalogs,
//! bitwise masks, and container header/footer signatures without rescanning multi-MB text dumps.

use crate::guardrails::QueryGuard;
use crate::models::{Chunk, ChunkMetadata, SubsystemType};
use panadiga_core::re::ghidra_maps::{ForensicAtlasDocument, GhidraBinaryMapsBundle};
use serde::Deserialize;
use std::{fs, path::Path};

use super::tokenizer::technical_tokenize;

#[derive(Deserialize)]
struct TrapsFile {
    #[serde(default)]
    traps: Vec<TrapItem>,
}

#[derive(Deserialize)]
struct TrapItem {
    id: String,
    #[serde(default)]
    category: String,
    #[serde(default)]
    severity: String,
    #[serde(default)]
    wrong_assumption: String,
    #[serde(default)]
    verified_ground_truth: String,
    #[serde(default)]
    automated_guard: String,
}

fn push_train_patch_chunks(
    guard: &QueryGuard,
    train_id: &str,
    path_str: &str,
    raw: &str,
    out: &mut Vec<Chunk>,
) {
    let Ok(train) = serde_json::from_str::<panadiga_core::ssot::FirmwareTrainProfile>(raw) else {
        return;
    };
    if let Some(prog_rst) = &train.prog_sata_bridge_reset_spec {
        let text = format!(
            "[SSOT Train] {} PROG SATA bridge reset {}ms->{}ms @ 0x{:08X} callee=0x{:08X} ({})",
            train_id,
            prog_rst.factory_wait_ms,
            prog_rst.patched_wait_ms,
            prog_rst.site.va,
            prog_rst.sleep_callee_va,
            prog_rst.site.description
        );
        out.push(make_ssot_chunk(
            guard,
            format!("ssot_train::{train_id}::prog_reset"),
            "SSOT Firmware Train Specs",
            path_str,
            format!("{train_id} PROG SATA Reset Spec"),
            text,
            1,
        ));
    }
    if let Some(s2) = &train.hdd_autoboot_spec {
        let text = format!(
            "[SSOT Train] {} hdd_autoboot_spec hook=0x{:08X} payload=0x{:08X} norfrom=0x{:08X} memcpy=0x{:08X} hdd_read=0x{:08X} extrhead_uncomp=0x{:08X}",
            train_id,
            s2.base_va.wrapping_add(s2.hook_offset),
            s2.base_va.wrapping_add(s2.payload_offset),
            s2.norfrom_fvu_base_va,
            s2.symbols.memcpy_va,
            s2.symbols.hdd_read_va,
            s2.symbols.extrhead_uncomp_va,
        );
        out.push(make_ssot_chunk(
            guard,
            format!("ssot_train::{train_id}::hdd_autoboot"),
            "SSOT Firmware Train Specs",
            path_str,
            format!("{train_id} SATA HDD Autoboot Spec"),
            text,
            2,
        ));
    }
    for (idx, b) in train.main_builds.iter().enumerate() {
        let rst = b.sata_bridge_reset_spec.as_ref().map_or_else(
            || "none".to_string(),
            |r| format!("0x{:08X}->sleep=0x{:08X}", r.site.va, r.sleep_callee_va),
        );
        let text = format!(
            "[SSOT MainBuild] {} train={} slot={} ver=0x{:04X} size={} tv={:?} chassis={:?} bgo={} detect={:?} flash={:?} reset={}",
            b.build_id,
            train_id,
            b.slot_name,
            b.frm_version_u16,
            b.unpacked_size,
            b.region_tv_standard,
            b.chassis_family,
            b.native_bgo_geometry_id,
            b.native_bgo_detect_va.map(|v| format!("0x{v:08X}")),
            b.native_bgo_flash_base_va.map(|v| format!("0x{v:08X}")),
            rst,
        );
        out.push(make_ssot_chunk(
            guard,
            format!("ssot_main::{train_id}::{}", b.build_id),
            "SSOT MAIN Build Specs",
            path_str,
            format!("{} ({})", b.slot_name, b.native_bgo_geometry_id),
            text,
            idx + 3,
        ));
    }
}

fn make_ssot_chunk(
    guard: &QueryGuard,
    id: String,
    doc_title: &str,
    path_str: &str,
    section_title: String,
    text: String,
    line_num: usize,
) -> Chunk {
    let tokens = technical_tokenize(&text, true);
    let extracted_entities = guard.process(&text).extracted_entities;
    Chunk {
        id,
        text,
        metadata: ChunkMetadata {
            doc_title: doc_title.to_string(),
            file_path: path_str.to_string(),
            section_title,
            hierarchy: vec!["Profiles".to_string(), "SSOT".to_string()],
            line_start: line_num,
            line_end: line_num,
            page: None,
            subsystem: SubsystemType::ReverseEngineering,
            extracted_entities,
        },
        tokens,
    }
}

/// Parses `profiles/traps/*.json` or `profiles/forensic_atlas/*.json` into compact high-signal RAG chunks.
pub(super) fn chunk_ssot_traps_or_atlas(guard: &QueryGuard, path: &Path) -> Vec<Chunk> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
    let path_str = path.to_string_lossy().to_string();

    if fname == "geometry_and_binary_traps.json" {
        let Ok(parsed) = serde_json::from_str::<TrapsFile>(&raw) else {
            return Vec::new();
        };
        return parsed
            .traps
            .into_iter()
            .enumerate()
            .map(|(i, t)| {
                let text = format!(
                    "[SSOT Trap Catalog] {} category={} severity={} | WrongAssumption: {} | VerifiedGroundTruth: {} | Guard: {}",
                    t.id,
                    t.category,
                    t.severity,
                    t.wrong_assumption,
                    t.verified_ground_truth,
                    t.automated_guard
                );
                make_ssot_chunk(
                    guard,
                    format!("ssot_trap::{}", t.id),
                    "SSOT Geometry & Binary Traps",
                    &path_str,
                    t.id,
                    text,
                    i + 1,
                )
            })
            .collect();
    }

    if fname == "firmware_forensic_atlas.json" {
        let Ok(atlas) = serde_json::from_str::<ForensicAtlasDocument>(&raw) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (idx, group) in atlas.headers_and_footers.chunks(8).enumerate() {
            let body = group
                .iter()
                .map(|h| {
                    format!(
                        "{} [{}] sig={} :: {}",
                        h.artifact, h.kind, h.signature, h.notes
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            out.push(make_ssot_chunk(
                guard,
                format!("ssot_atlas_hdr::{idx}"),
                "SSOT Forensic Atlas Headers",
                &path_str,
                format!("Headers & Footers #{idx}"),
                format!("[Forensic Atlas Headers & Footers]\n{body}"),
                idx + 1,
            ));
        }
        for (idx, group) in atlas.hex_constants.chunks(16).enumerate() {
            let body = group
                .iter()
                .map(|x| {
                    format!(
                        "{} class={} count={} VAs=[{}]",
                        x.hex,
                        x.category,
                        x.function_count,
                        x.sample_vas.join(",")
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            out.push(make_ssot_chunk(
                guard,
                format!("ssot_atlas_hex::{idx}"),
                "SSOT Forensic Atlas Hex Constants",
                &path_str,
                format!("Hex/MMIO Constants #{idx}"),
                format!("[Forensic Atlas Hex & MMIO Constants]\n{body}"),
                idx + 1,
            ));
        }
        for (idx, group) in atlas.bitwise_patterns.chunks(16).enumerate() {
            let body = group
                .iter()
                .map(|b| {
                    format!(
                        "`{}` count={} VAs=[{}]",
                        b.pattern,
                        b.occurrence_count,
                        b.sample_vas.join(",")
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            out.push(make_ssot_chunk(
                guard,
                format!("ssot_atlas_bw::{idx}"),
                "SSOT Forensic Atlas Bitwise Masks",
                &path_str,
                format!("Bitwise Masks #{idx}"),
                format!("[Forensic Atlas Bitwise Masks]\n{body}"),
                idx + 1,
            ));
        }
        for (idx, group) in atlas.functions.chunks(8).enumerate() {
            let body = group
                .iter()
                .map(|f| {
                    format!(
                        "{} {} @ {} ({} B) prog={} hex=[{}]",
                        f.name,
                        f.alias,
                        f.va,
                        f.size_bytes,
                        f.program,
                        f.hex_constants.join(",")
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            out.push(make_ssot_chunk(
                guard,
                format!("ssot_atlas_fn::{idx}"),
                "SSOT Forensic Atlas Doc Functions",
                &path_str,
                format!("Doc Functions #{idx}"),
                format!("[Forensic Atlas Disassembled Doc Functions]\n{body}"),
                idx + 1,
            ));
        }
        return out;
    }

    if fname == "ghidra_binary_maps.json" {
        let Ok(bundle) = serde_json::from_str::<GhidraBinaryMapsBundle>(&raw) else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(bundle.entries.len() + 1);
        out.push(make_ssot_chunk(
            guard,
            "ssot_gmap::summary".to_string(),
            "Ghidra Binary Maps Catalog",
            &path_str,
            "Catalog Summary".to_string(),
            format!(
                "[Ghidra Binary Maps] total={} analyzed_executables={} mn103s_zero_undef={} containers={} bundle_sha256={}",
                bundle.total_catalog_binaries,
                bundle.analyzed_executable_programs,
                bundle.mn103s_zero_undef_programs,
                bundle.non_executable_or_container_count,
                bundle.bundle_sha256,
            ),
            1,
        ));
        for (idx, e) in bundle.entries.iter().enumerate() {
            let text = format!(
                "[Ghidra Binary Map] program={} file={} model={} train={} stage={} isa={} base={} size={}B exec={} insns={} funcs={} decomp={} undef={} zero_undef={} non_exec={:?} sha256={}",
                e.program_id,
                e.unique_name,
                e.model_id,
                e.firmware_train_id.as_deref().unwrap_or("-"),
                e.stage_kind,
                e.language_id.as_deref().unwrap_or("-"),
                e.base_va_hex,
                e.size_bytes,
                e.executable,
                e.instructions,
                e.functions,
                e.decompiled_functions,
                e.undefined_code_bytes,
                e.gate_all_zero_undef,
                e.non_executable_reason.as_deref().unwrap_or("-"),
                e.sha256,
            );
            out.push(make_ssot_chunk(
                guard,
                format!("ssot_gmap::{}", e.program_id),
                "Ghidra Binary Maps Catalog",
                &path_str,
                format!("{} ({})", e.program_id, e.model_id),
                text,
                idx + 2,
            ));
        }
        return out;
    }

    if path_str.contains("firmware_trains") && fname.ends_with(".json") {
        let mut out = Vec::new();
        let train_id = fname.strip_suffix(".json").unwrap_or(fname);
        push_train_patch_chunks(guard, train_id, &path_str, &raw, &mut out);
        return out;
    }

    Vec::new()
}

/// Summarizes a v2 relational SSOT JSON (`models/`, `boards/`, `flash_chips/`, `socs/`, `nor_layouts/`)
/// into one dense searchable RAG chunk while preserving exact file path provenance.
pub(crate) fn chunk_profile_json(guard: &QueryGuard, file_path: &Path) -> Vec<Chunk> {
    let Ok(raw) = fs::read_to_string(file_path) else {
        return Vec::new();
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return Vec::new();
    };
    let Some(obj) = val.as_object() else {
        return Vec::new();
    };
    let stem = file_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("profile");
    let collection = file_path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .unwrap_or("profiles");
    let entity_id = obj
        .get("model_id")
        .or_else(|| obj.get("id"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or(stem);

    let mut summary_parts = Vec::new();
    for (k, v) in obj {
        if let Some(s) = v.as_str() {
            if !s.trim().is_empty() && s.len() <= 160 {
                summary_parts.push(format!("{k}={s}"));
            }
        } else if v.is_number() || v.is_boolean() {
            summary_parts.push(format!("{k}={v}"));
        } else if let Some(arr) = v.as_array() {
            let short: Vec<&str> = arr
                .iter()
                .filter_map(serde_json::Value::as_str)
                .take(6)
                .collect();
            if !short.is_empty() {
                summary_parts.push(format!("{k}=[{}]", short.join(", ")));
            }
        } else if k == "claims"
            && let Some(claims_obj) = v.as_object()
        {
            let tiers: Vec<String> = claims_obj
                .iter()
                .filter_map(|(axis, cv)| {
                    cv.get("tier")
                        .and_then(serde_json::Value::as_str)
                        .map(|tier| format!("{axis}:{tier}"))
                })
                .collect();
            if !tiers.is_empty() {
                summary_parts.push(format!("claims=[{}]", tiers.join(", ")));
            }
        } else if k == "evidence"
            && let Some(tier) = v.get("tier").and_then(serde_json::Value::as_str)
        {
            summary_parts.push(format!("evidence_tier={tier}"));
        }
    }

    let path_str = file_path.to_string_lossy().to_string();
    let text = format!(
        "[SSOT Profile ({collection})] {entity_id} | {}",
        summary_parts.join(" | ")
    );
    vec![make_ssot_chunk(
        guard,
        format!("ssot_profile::{collection}::{entity_id}"),
        &format!("SSOT Profile Catalog ({collection})"),
        &path_str,
        format!("{collection}/{entity_id}"),
        text,
        1,
    )]
}

#[cfg(test)]
#[path = "ssot_atlas_tests.rs"]
mod tests;
