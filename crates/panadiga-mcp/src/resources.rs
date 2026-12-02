//! MCP Resources (`resources/list`, `resources/read`) exposing Panadiga SSOT specs and documentation.

use anyhow::{Result, bail};
use panadiga_core::constants::{
    AM34_FLASH_BASE, AM34_FLASH_CRITICAL_IPL_SIZE, AM34_FLASH_IPL_SIZE, AM34_FLASH_SIZE,
    AM34_FLASH_UNCACHED_BASE, AM34_FORBIDDEN_LETHAL_REG, AM34_NVRAM_BASE,
    AM34_SYSTEM_MEMORY_REGIONS, SPANSION_NVRAM_SIZE_BYTES,
};
use panadiga_core::re::ghidra_maps::{
    load_forensic_atlas, load_ghidra_binary_maps, lookup_ghidra_map_program,
};
use panadiga_core::re::symbol_index::{list_symbol_indexes, load_symbol_index};
use panadiga_core::ssot::{
    HardwareProfileRegistry, build_hardware_ssot_spec, get_diga_model_catalog_dto,
};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

pub use crate::resource_formatters::MAX_MCP_RESOURCE_BYTES;
pub(crate) use crate::resource_formatters::truncate_mcp_text_to_cap;
use crate::resource_formatters::{
    collect_markdown_docs, json_resource_response, serialize_array_or_envelope_bounded,
    serialize_collection_bounded, serialize_json_bounded, serialize_profile_bounded,
};

pub fn list_resources(workspace_root: &Path) -> Vec<Value> {
    let mut resources = vec![
        json!({
            "uri": "panadiga://invariants",
            "name": "Physical & Forensic Safety Invariants",
            "description": "Voltage caps (3.3V max LVTTL / NSW5V GP3 Hi-Z), P7501 power rules, Spansion Flash/IPL lockouts, MEIHFS raw image immutability.",
            "mimeType": "application/json"
        }),
        json!({
            "uri": "panadiga://memory-map",
            "name": "Matsushita AM34 / MN103S Physical Memory Map",
            "description": "Authoritative bus regions for SRAM, SDRAM, Spansion NOR Flash, IPL bootloader, NVRAM U99, ASIC & PATA MMIO.",
            "mimeType": "application/json"
        }),
        json!({
            "uri": "panadiga://pinout-p7501-uart",
            "name": "P7501 (TO WRITE JIGU) Async UART 115200 8N1 & RP2040/RP2350 Wiring",
            "description": "Primary DMR-EH55 P7501 discrete buffer mapping (SW_UART, XRESET, UARTM2P_T/Q7514, GND, NSW5V Hi-Z ONLY, UARTP2M_T) plus voltage limits.",
            "mimeType": "application/json"
        }),
        json!({
            "uri": "panadiga://visual-catalog",
            "name": "DMR-EH55 Curated Visual Catalog (238 PNGs)",
            "description": "Structured JSON index (docs/assets/visual_manifest.json) of all 238 curated schematic, PCB foil, and vector CAD PNG crops.",
            "mimeType": "application/json"
        }),
        json!({
            "uri": "panadiga://models-catalog",
            "name": "Panasonic DIGA Hardware Catalog",
            "description": "Supported DIGA models, Flash chips, NVRAM offsets, and SoC profiles.",
            "mimeType": "application/json"
        }),
        json!({
            "uri": "panadiga://pico-commands",
            "name": "PicoFW P7501 Async UART Serial Protocol Command Catalog",
            "description": "Complete command set implemented by firmware/picofw (PING, STATUS, PINCHECK, BUSDIAG, BOOTCAP, JIGBOOT, UARTMON, UARTSEND, ISOLATE, LIVE_CAPTURE, BRIDGE, GDB RSP).",
            "mimeType": "application/json"
        }),
        json!({
            "uri": "panadiga://ghidra-maps",
            "name": "Ghidra Binary Maps Index (82 Binaries / 57 Analyzed)",
            "description": "Compact JSON catalog of all 82 audited firmware binaries, MN103S/SPARC Zero-Undef counts, base VAs, and SHA-256 digests (<= 32 KiB; query individual programs at panadiga://ghidra-maps/<program_id> or via panadiga_ghidra_atlas).",
            "mimeType": "application/json"
        }),
        json!({
            "uri": "panadiga://forensic-atlas",
            "name": "Forensic Atlas Summary & Headers (55 MN103S Zero-Undef)",
            "description": "Compact Forensic Atlas summary, headers/footers, and top MMIO/bitwise anchors (<= 32 KiB; full query via panadiga_ghidra_atlas or panadiga_rag_query).",
            "mimeType": "application/json"
        }),
    ];

    let effective_root = crate::workspace::resolve_effective_workspace_for(workspace_root, "docs");
    let docs_root = effective_root.join("docs");
    let mut md_files = Vec::new();
    for resolved in HardwareProfileRegistry::builtin().list_models() {
        resources.push(json!({
            "uri": format!("panadiga://profiles/{}", resolved.manifest.model_id),
            "name": format!("DIGA Profile: {}", resolved.manifest.model_id),
            "description": format!(
                "Resolved hardware/firmware/layout manifest for {} ({})",
                resolved.manifest.model_id, resolved.manifest.series
            ),
            "mimeType": "application/json"
        }));
    }
    for (train_id, module, _) in list_symbol_indexes(&effective_root) {
        resources.push(json!({
            "uri": format!("panadiga://symbols/{train_id}/{module}"),
            "name": format!("Symbols: {train_id}/{module}"),
            "description": format!(
                "Train-keyed function, ABI, caller/callee, xref & side-effect dictionary for {train_id} ({module})."
            ),
            "mimeType": "application/json"
        }));
    }
    collect_markdown_docs(&docs_root, &mut md_files);

    for path in md_files.into_iter().take(250) {
        if let Ok(rel) = path.strip_prefix(&effective_root) {
            let rel_posix = rel.to_string_lossy().replace('\\', "/");
            let size_bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            let title = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("doc")
                .replace('_', " ");
            let size_note = if size_bytes > MAX_MCP_RESOURCE_BYTES as u64 {
                format!(" ({size_bytes} B; truncated @ 32 KiB — prefer rag/search)")
            } else {
                format!(" ({size_bytes} B)")
            };
            resources.push(json!({
                "uri": format!("panadiga://{}", rel_posix),
                "name": title,
                "description": format!("Technical dossier: {}{}", rel_posix, size_note),
                "mimeType": "text/markdown"
            }));
        }
    }

    resources
}

pub fn read_resource(uri: &str, workspace_root: &Path) -> Result<Value> {
    match uri {
        "panadiga://invariants" => {
            let spec = build_hardware_ssot_spec();
            let payload = json!({
                "max_nominal_voltage_v": spec.thresholds.nominal_vdd_volts,
                "max_safe_voltage_v": spec.thresholds.max_vdd_ceiling_volts,
                "min_safe_voltage_v": spec.thresholds.safe_operating_min_volts,
                "min_vdd_threshold_v": spec.thresholds.min_vdd_threshold_volts,
                "p7501_never_power_pico": true,
                "pin1_sw_uart_gp26_max_ma": 10,
                "pin2_xreset_gp5_open_drain_only": true,
                "pin5_nsw5v_gp3_hiz_only": true,
                "pin6_uartp2m_rx_gp2": true,
                "spansion_bus_base": format!("0x{:08X}", AM34_FLASH_BASE),
                "spansion_uncached_bus_base": format!("0x{:08X}", AM34_FLASH_UNCACHED_BASE),
                "spansion_total_bytes": AM34_FLASH_SIZE,
                "ipl_layer1_ro_bytes": AM34_FLASH_CRITICAL_IPL_SIZE,
                "ipl_layer1_ro_sectors": "SA0..SA10 (8x8K + 3x64K = 256 KiB permanent E05)",
                "upper_nor_layer2_default_ro_bytes": AM34_FLASH_IPL_SIZE - AM34_FLASH_CRITICAL_IPL_SIZE,
                "upper_nor_layer2_unlock_token": "CONFIRM_UPPER_NOR",
                "nvram_mutable_bus_base": format!("0x{:08X}", AM34_NVRAM_BASE),
                "nvram_mutable_size_bytes": SPANSION_NVRAM_SIZE_BYTES,
                "forbidden_lethal_register": format!("0x{:08X}", AM34_FORBIDDEN_LETHAL_REG),
                "forensic_raw_dumps_immutable": true,
            });
            let text = serialize_json_bounded(uri, &payload, MAX_MCP_RESOURCE_BYTES)?;
            Ok(json_resource_response(uri, text))
        }
        "panadiga://memory-map" => {
            let regions: Vec<Value> = AM34_SYSTEM_MEMORY_REGIONS
                .iter()
                .map(|r| r.to_json_value())
                .collect();
            let text = serialize_array_or_envelope_bounded(uri, &regions, MAX_MCP_RESOURCE_BYTES)?;
            Ok(json_resource_response(uri, text))
        }
        "panadiga://pinout-p7501-uart" => {
            let spec = build_hardware_ssot_spec();
            let payload = json!({
                "connector": "P7501 (JST B6B-ZR-3R4 TO JIGU) Async UART 115200 8N1",
                "pinout": spec.pinout,
                "thresholds": spec.thresholds,
                "breakin_modes": spec.breakin_modes,
            });
            let text = serialize_json_bounded(uri, &payload, MAX_MCP_RESOURCE_BYTES)?;
            Ok(json_resource_response(uri, text))
        }
        "panadiga://visual-catalog" => {
            let summary = crate::tools::visuals::load_visual_catalog_summary_json(
                workspace_root,
                MAX_MCP_RESOURCE_BYTES,
            )
            .map_err(|e| anyhow::anyhow!(e))?;
            Ok(json_resource_response(uri, summary))
        }
        "panadiga://models-catalog" => {
            let catalog = get_diga_model_catalog_dto();
            let text = serialize_array_or_envelope_bounded(uri, &catalog, MAX_MCP_RESOURCE_BYTES)?;
            Ok(json_resource_response(uri, text))
        }
        "panadiga://pico-commands" => {
            let spec = build_hardware_ssot_spec();
            let text = serialize_array_or_envelope_bounded(
                uri,
                &spec.pico_commands,
                MAX_MCP_RESOURCE_BYTES,
            )?;
            Ok(json_resource_response(uri, text))
        }
        "panadiga://ghidra-maps" => {
            let effective_root = crate::workspace::resolve_profiles_catalog_root(workspace_root);
            let bundle = load_ghidra_binary_maps(&effective_root)?;
            let compact_entries: Vec<Value> = bundle
                .entries
                .iter()
                .map(|e| {
                    json!({
                        "program_id": e.program_id,
                        "model_id": e.model_id,
                        "train": e.firmware_train_id,
                        "stage": e.stage_kind,
                        "lang": e.language_id,
                        "base": e.base_va_hex,
                        "size": e.size_bytes,
                        "exec": e.executable,
                        "zero_undef": e.gate_all_zero_undef,
                    })
                })
                .collect();
            let text = serialize_collection_bounded(
                &compact_entries,
                MAX_MCP_RESOURCE_BYTES,
                |slice, truncated| {
                    json!({
                        "schema_version": bundle.schema_version,
                        "total_catalog_binaries": bundle.total_catalog_binaries,
                        "analyzed_executable_programs": bundle.analyzed_executable_programs,
                        "mn103s_zero_undef_programs": bundle.mn103s_zero_undef_programs,
                        "non_executable_or_container_count": bundle.non_executable_or_container_count,
                        "bundle_sha256": bundle.bundle_sha256,
                        "truncated": truncated,
                        "returned_entries": slice.len(),
                        "entries": slice,
                    })
                },
            )?;
            Ok(json_resource_response(uri, text))
        }
        "panadiga://forensic-atlas" => {
            let effective_root = crate::workspace::resolve_profiles_catalog_root(workspace_root);
            let atlas = load_forensic_atlas(&effective_root)?;
            let build_atlas = |hex_n: usize, bit_n: usize| {
                let total_hex = atlas.hex_constants.len();
                let total_bit = atlas.bitwise_patterns.len();
                let total_functions = atlas.functions.len();
                let shown_hex = hex_n.min(total_hex);
                let shown_bit = bit_n.min(total_bit);
                let truncated =
                    shown_hex < total_hex || shown_bit < total_bit || total_functions > 0;
                json!({
                    "schema_version": atlas.schema_version,
                    "atlas_sha256": atlas.atlas_sha256,
                    "summary": atlas.summary,
                    "headers_and_footers": atlas.headers_and_footers,
                    "truncated": truncated,
                    "total_hex_constants": total_hex,
                    "shown_hex_constants": shown_hex,
                    "total_bitwise_patterns": total_bit,
                    "shown_bitwise_patterns": shown_bit,
                    "total_functions": total_functions,
                    "shown_functions": 0usize,
                    "top_hex_constants": atlas.hex_constants.iter().take(hex_n).collect::<Vec<_>>(),
                    "top_bitwise_patterns": atlas.bitwise_patterns.iter().take(bit_n).collect::<Vec<_>>(),
                    "note": "Summary resource omits individual functions; use panadiga_ghidra_atlas or panadiga_rag_query for full unfiltered atlas and function search."
                })
            };
            let mut chosen: Option<String> = None;
            for (hn, bn) in [(48usize, 32usize), (24, 16), (12, 8), (4, 4), (0, 0)] {
                let payload = build_atlas(hn, bn);
                let pretty = serde_json::to_string_pretty(&payload)?;
                if pretty.len() <= MAX_MCP_RESOURCE_BYTES {
                    chosen = Some(pretty);
                    break;
                }
                let compact = serde_json::to_string(&payload)?;
                if compact.len() <= MAX_MCP_RESOURCE_BYTES {
                    chosen = Some(compact);
                    break;
                }
            }
            let text = match chosen {
                Some(s) => s,
                None => serialize_json_bounded(uri, &build_atlas(0, 0), MAX_MCP_RESOURCE_BYTES)?,
            };
            Ok(json_resource_response(uri, text))
        }
        other if other.starts_with("panadiga://ghidra-maps/") => {
            let program_id = other.trim_start_matches("panadiga://ghidra-maps/");
            let effective_root = crate::workspace::resolve_profiles_catalog_root(workspace_root);
            let entry = lookup_ghidra_map_program(&effective_root, program_id)?;
            let val = serde_json::to_value(&entry)?;
            let text = serialize_json_bounded(uri, &val, MAX_MCP_RESOURCE_BYTES)?;
            Ok(json_resource_response(uri, text))
        }
        other if other.starts_with("panadiga://profiles/") => {
            let model_id = other.trim_start_matches("panadiga://profiles/");
            let resolved = HardwareProfileRegistry::builtin().resolve_model(model_id)?;
            let text = serialize_profile_bounded(uri, &resolved, MAX_MCP_RESOURCE_BYTES)?;
            Ok(json_resource_response(uri, text))
        }
        other if other.starts_with("panadiga://symbols/") => {
            let tail = other.trim_start_matches("panadiga://symbols/");
            let Some((train_id, module)) = tail.split_once('/') else {
                bail!(
                    "Invalid symbol resource URI '{uri}': expected panadiga://symbols/<train_id>/<module>"
                );
            };
            let effective_root = crate::workspace::resolve_profiles_catalog_root(workspace_root);
            let sym_idx = load_symbol_index(&effective_root, train_id, module)?;
            let text = serialize_collection_bounded(
                &sym_idx.functions,
                MAX_MCP_RESOURCE_BYTES,
                |slice, truncated| {
                    json!({
                        "schema_version": sym_idx.schema_version,
                        "firmware_train_id": sym_idx.firmware_train_id,
                        "module": sym_idx.module,
                        "sha256": sym_idx.sha256,
                        "base_va": sym_idx.base_va,
                        "size_bytes": sym_idx.size_bytes,
                        "function_count": sym_idx.function_count,
                        "destructive_function_count": sym_idx.destructive_function_count,
                        "truncated": truncated,
                        "returned_functions": slice.len(),
                        "note": "Use panadiga_symbol_lookup for full-dictionary filtering by VA, caller, callee, xref, or side_effect.",
                        "functions": slice,
                    })
                },
            )?;
            Ok(json_resource_response(uri, text))
        }
        other if other.starts_with("panadiga://docs/") => {
            use std::io::Read;
            let tail = other.trim_start_matches("panadiga://docs/");
            let effective_root =
                crate::workspace::resolve_effective_workspace_for(workspace_root, "docs");
            let docs_root = effective_root.join("docs");
            let canon_docs = fs::canonicalize(&docs_root)
                .map_err(|_| anyhow::anyhow!("Docs root unavailable for resource: {}", uri))?;
            let full_path = crate::workspace::resolve_workspace_path(&canon_docs, tail)?;
            if !full_path.starts_with(&canon_docs) || !full_path.is_file() {
                bail!("Document resource not found: {}", uri);
            }
            let allowed_ext = full_path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("txt")
                });
            if !allowed_ext {
                bail!(
                    "Unsupported docs resource extension (only .md/.txt allowed): {}",
                    uri
                );
            }
            let file = fs::File::open(&full_path)?;
            let mut bounded = Vec::with_capacity(MAX_MCP_RESOURCE_BYTES.min(8192));
            file.take((MAX_MCP_RESOURCE_BYTES as u64).saturating_add(1))
                .read_to_end(&mut bounded)?;
            let raw = String::from_utf8_lossy(&bounded);
            let text = truncate_mcp_text_to_cap(&raw, MAX_MCP_RESOURCE_BYTES, uri);
            let mime = if full_path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("txt"))
            {
                "text/plain"
            } else {
                "text/markdown"
            };
            Ok(json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": mime,
                    "text": text
                }]
            }))
        }
        _ => bail!("Unknown Panadiga resource URI: {}", uri),
    }
}
