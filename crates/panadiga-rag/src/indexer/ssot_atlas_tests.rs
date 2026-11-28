use super::*;
use serde_json::json;

#[test]
fn forensic_atlas_and_binary_maps_index_without_truncation() {
    let dir = std::env::temp_dir().join(format!("panadiga_rag_atlas_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("mkdir");

    let hexes: Vec<serde_json::Value> = (0..120)
        .map(|i| {
            json!({
                "hex": format!("0x8800{:04X}", i * 4),
                "category": "MMIO_SYS",
                "function_count": i + 1,
                "sample_vas": ["0x50401000"]
            })
        })
        .collect();
    let bitmasks: Vec<serde_json::Value> = (0..80)
        .map(|i| {
            json!({
                "pattern": format!("& 0x{:02X}", i),
                "occurrence_count": i + 1,
                "sample_vas": ["0x50402000"]
            })
        })
        .collect();
    let atlas_path = dir.join("firmware_forensic_atlas.json");
    fs::write(
        &atlas_path,
        serde_json::to_vec(&json!({
            "schema_version": 1,
            "summary": {},
            "headers_and_footers": [
                { "artifact": "M6930LB", "kind": "HW", "signature": "M6930LB", "notes": "BR" }
            ],
            "hex_constants": hexes,
            "bitwise_patterns": bitmasks,
            "functions": [
                {
                    "program": "BOOT.bin",
                    "source_file": "doc_boot.txt",
                    "va": "0x44000100",
                    "name": "boot_init",
                    "alias": "boot_init",
                    "size_bytes": 32,
                    "hex_constants": ["0x88000000"]
                }
            ],
            "atlas_sha256": "abc"
        }))
        .expect("json"),
    )
    .expect("write atlas");

    let gmap_path = dir.join("ghidra_binary_maps.json");
    fs::write(
        &gmap_path,
        serde_json::to_vec(&json!({
            "schema_version": "1.0.0",
            "total_catalog_binaries": 2,
            "analyzed_executable_programs": 1,
            "mn103s_zero_undef_programs": 1,
            "non_executable_or_container_count": 1,
            "bundle_sha256": "def",
            "entries": [
                {
                    "program_id": "BOOT",
                    "unique_name": "BOOT.BIN",
                    "sha256": "00",
                    "model_id": "DMR-EH55",
                    "firmware_train_id": "loader_ver061_toc48_main57",
                    "stage_kind": "PROG",
                    "language_id": "mn10300:LE:32:default",
                    "base_va_hex": "0x44000000",
                    "size_bytes": 262144,
                    "executable": true,
                    "instructions": 100,
                    "functions": 10,
                    "decompiled_functions": 10,
                    "undefined_code_bytes": 0,
                    "mn_todo_in_functions": 0,
                    "bad_instruction_bookmarks": 0,
                    "gate_all_zero_undef": true
                }
            ]
        }))
        .expect("json"),
    )
    .expect("write maps");

    let guard = QueryGuard::new();
    let atlas_chunks = chunk_ssot_traps_or_atlas(&guard, &atlas_path);
    assert!(
        atlas_chunks
            .iter()
            .any(|c| c.id == "ssot_atlas_hex::7" && c.text.contains("0x880001DC")),
        "hex_constants must not be truncated at 96"
    );
    assert!(
        atlas_chunks
            .iter()
            .any(|c| c.id == "ssot_atlas_bw::4" && c.text.contains("& 0x4F")),
        "bitwise_patterns must not be truncated at 64"
    );
    assert!(
        atlas_chunks
            .iter()
            .any(|c| c.id == "ssot_atlas_fn::0" && c.text.contains("boot_init"))
    );

    let gmap_chunks = chunk_ssot_traps_or_atlas(&guard, &gmap_path);
    assert_eq!(gmap_chunks.len(), 2);
    assert!(gmap_chunks.iter().any(|c| c.id == "ssot_gmap::BOOT"));

    let _ = fs::remove_dir_all(&dir);
}
