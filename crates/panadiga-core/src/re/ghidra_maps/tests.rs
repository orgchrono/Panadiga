#![deny(unsafe_code)]

use std::fs;
use std::path::PathBuf;

use serde_json::json;

use super::{GhidraMapQuery, lookup_ghidra_map_program, query_ghidra_maps};

fn create_temp_atlas_ws(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("panadiga_gmap_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let atlas_dir = dir.join("profiles").join("forensic_atlas");
    fs::create_dir_all(&atlas_dir).expect("create atlas fixture dir");

    let maps = json!({
        "schema_version": "1.0.0",
        "total_catalog_binaries": 2,
        "analyzed_executable_programs": 1,
        "mn103s_zero_undef_programs": 1,
        "non_executable_or_container_count": 1,
        "bundle_sha256": "deadbeef",
        "entries": [
            {
                "program_id": "SYNTH_BOOT",
                "unique_name": "SYNTH_BOOT.bin",
                "sha256": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
                "model_id": "DMR-EH55",
                "firmware_train_id": "loader_ver061_toc48_main57",
                "stage_kind": "PROG",
                "language_id": "mn10300:LE:32:default",
                "base_va_hex": "0x50400000",
                "size_bytes": 262144,
                "executable": true,
                "instructions": 1000,
                "functions": 25,
                "decompiled_functions": 25,
                "undefined_code_bytes": 0,
                "mn_todo_in_functions": 0,
                "bad_instruction_bookmarks": 0,
                "gate_all_zero_undef": true,
                "capabilities": {}
            },
            {
                "program_id": "SYNTH_AUX",
                "unique_name": "SYNTH_AUX.bin",
                "sha256": "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210",
                "model_id": "DMR-EH55",
                "firmware_train_id": "loader_ver061_toc48_main57",
                "stage_kind": "AUX",
                "language_id": null,
                "base_va_hex": "0x00000000",
                "size_bytes": 65536,
                "executable": false,
                "instructions": 0,
                "functions": 0,
                "decompiled_functions": 0,
                "undefined_code_bytes": 0,
                "mn_todo_in_functions": 0,
                "bad_instruction_bookmarks": 0,
                "gate_all_zero_undef": false,
                "non_executable_reason": "TVGOS_ASSET_BUNDLE_PNG",
                "capabilities": {}
            }
        ]
    });
    fs::write(
        atlas_dir.join("ghidra_binary_maps.json"),
        serde_json::to_vec_pretty(&maps).expect("serialize maps"),
    )
    .expect("write maps");

    let atlas = json!({
        "schema_version": 1,
        "summary": {
            "mn103s_zero_undef_programs": 1,
            "fleet_analyzed_programs": 1,
            "fleet_total_instructions": 1000,
            "fleet_total_functions": 25,
            "doc_functions_indexed": 1,
            "symbol_index_files": 1,
            "hex_constants_indexed": 1,
            "bitwise_patterns_indexed": 1,
            "headers_and_footers_indexed": 1,
            "traps_indexed": 13
        },
        "headers_and_footers": [
            {
                "artifact": "M6930LB",
                "kind": "HW_STRING",
                "signature": "M6930LB",
                "notes": "BR NTSC-M/PAL-M chassis"
            }
        ],
        "hex_constants": [
            {
                "hex": "0x88000000",
                "category": "MMIO_SYS",
                "function_count": 3,
                "sample_vas": ["0x50401234"]
            },
            {
                "hex": "0x8800002C",
                "category": "MMIO_SYS",
                "function_count": 2,
                "sample_vas": ["0x50401238"]
            }
        ],
        "bitwise_patterns": [
            {
                "pattern": "& 0xFF",
                "occurrence_count": 12,
                "sample_vas": ["0x50401234"]
            }
        ],
        "functions": [
            {
                "program": "SYNTH_BOOT.bin",
                "source_file": "doc_prog.txt",
                "va": "0x50401234",
                "name": "aiof_init",
                "alias": "aiof_init",
                "size_bytes": 64,
                "callers": [],
                "callees": [],
                "hex_constants": ["0x88000000"],
                "bitwise_ops": ["& 0xFF"]
            }
        ],
        "atlas_sha256": "cafebabe"
    });
    fs::write(
        atlas_dir.join("firmware_forensic_atlas.json"),
        serde_json::to_vec_pretty(&atlas).expect("serialize atlas"),
    )
    .expect("write atlas");
    dir
}

#[test]
fn va_span_interval_query_and_atlas_search_work_deterministically() {
    let ws = create_temp_atlas_ws("span_query");

    let by_va = query_ghidra_maps(
        &ws,
        &GhidraMapQuery {
            va: Some("0x50401234".to_string()),
            include_atlas: true,
            ..GhidraMapQuery::default()
        },
    )
    .expect("query by VA");
    assert_eq!(by_va.matched_count, 1);
    assert_eq!(by_va.entries[0].program_id, "SYNTH_BOOT");
    assert_eq!(by_va.matching_hex_constants.len(), 1);
    assert_eq!(by_va.matching_doc_functions[0].name, "aiof_init");

    let out_of_range = query_ghidra_maps(
        &ws,
        &GhidraMapQuery {
            va: Some("0x50440000".to_string()),
            ..GhidraMapQuery::default()
        },
    )
    .expect("exclusive hi bound");
    assert_eq!(out_of_range.matched_count, 0);

    let prog = lookup_ghidra_map_program(&ws, "SYNTH_AUX").expect("lookup aux");
    assert!(!prog.executable);
    assert!(prog.va_span().is_some());

    let _ = fs::remove_dir_all(&ws);
}

#[test]
fn real_workspace_ghidra_binary_maps_report_57_analyzed_and_55_zero_undef() {
    let root = crate::constants::resolve_workspace_root();
    let maps_path = super::ghidra_maps_path(&root);
    assert!(
        maps_path.is_file(),
        "tracked SSOT ghidra_binary_maps.json missing at {}",
        maps_path.display()
    );
    let resp = query_ghidra_maps(
        &root,
        &GhidraMapQuery {
            include_atlas: true,
            search: Some("0xFFFF".to_string()),
            limit: Some(100),
            ..GhidraMapQuery::default()
        },
    )
    .expect("query real maps");
    assert_eq!(resp.total_catalog_binaries, 82);
    assert_eq!(resp.analyzed_executable_programs, 57);
    assert_eq!(resp.mn103s_zero_undef_programs, 55);
    assert!(!resp.matching_hex_constants.is_empty());
}

#[test]
fn query_ghidra_maps_reports_atlas_truncation_and_total_match_counts() {
    let ws = create_temp_atlas_ws("truncation");
    let resp = query_ghidra_maps(
        &ws,
        &GhidraMapQuery {
            include_atlas: true,
            search: Some("0x8800".to_string()),
            limit: Some(1),
            ..GhidraMapQuery::default()
        },
    )
    .expect("truncated query succeeds");
    assert!(resp.atlas_truncated);
    assert_eq!(resp.matching_hex_constants.len(), 1);
    assert_eq!(resp.total_matching_hex_constants, 2);
    assert_eq!(resp.total_matching_doc_functions, 1);
    let _ = fs::remove_dir_all(&ws);
}
