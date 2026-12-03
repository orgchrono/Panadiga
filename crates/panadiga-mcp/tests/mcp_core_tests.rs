use panadiga_core::constants::{
    AM34_SYSTEM_MEMORY_REGIONS, SPANSION_BOOTLOADER_SIZE_BYTES, SPANSION_FLASH_SIZE_BYTES,
    SPANSION_NVRAM_BASE_OFFSET,
};
use panadiga_mcp::{
    McpSecurityPolicy, execute_tool, execute_tool_with_policy, prompts, resources,
    run_stdio_with_io, tool_definitions,
};
use serde_json::{Value, json};
use std::fs;
use std::io::Cursor;
use std::path::Path;
#[test]
fn test_tool_definitions_and_memory_map() {
    let defs = tool_definitions();
    assert_eq!(defs.len(), 27);

    let all = execute_tool("panadiga_memory_map", &json!({}), Path::new(".")).unwrap();
    assert_eq!(all["total"], AM34_SYSTEM_MEMORY_REGIONS.len());

    let nvram = execute_tool(
        "panadiga_memory_map",
        &json!({ "filter_name": "nvram_u99" }),
        Path::new("."),
    )
    .unwrap();
    assert_eq!(nvram["total"], 1);
    assert_eq!(nvram["regions"][0]["start"], "0x807F0000");
}

#[test]
fn test_safety_check_invariants() {
    let overvolt = execute_tool(
        "panadiga_safety_check",
        &json!({ "voltage": 5.0 }),
        Path::new("."),
    )
    .unwrap();
    assert_eq!(overvolt["safe"], false);
    assert!(
        overvolt["violations"][0]
            .as_str()
            .unwrap()
            .contains("VOLTAGE_VIOLATION")
    );

    let safe_volt = execute_tool(
        "panadiga_safety_check",
        &json!({ "voltage": 3.3 }),
        Path::new("."),
    )
    .unwrap();
    assert_eq!(safe_volt["safe"], true);

    let ipl_write = execute_tool(
        "panadiga_safety_check",
        &json!({ "address": "0x80000100" }),
        Path::new("."),
    )
    .unwrap();
    assert_eq!(ipl_write["safe"], false);
    assert!(
        ipl_write["violations"][0]
            .as_str()
            .unwrap()
            .contains("FLASH_WRITE_VIOLATION")
    );

    let nvram_write = execute_tool(
        "panadiga_safety_check",
        &json!({ "address": "0x807F0000" }),
        Path::new("."),
    )
    .unwrap();
    assert_eq!(nvram_write["safe"], true);
    assert!(
        nvram_write["address_status"]
            .as_str()
            .unwrap()
            .contains("mutable NVRAM")
    );

    let uncached_ipl = execute_tool(
        "panadiga_safety_check",
        &json!({ "address": "0x84000000" }),
        Path::new("."),
    )
    .unwrap();
    assert_eq!(uncached_ipl["safe"], false);
    assert!(
        uncached_ipl["violations"][0]
            .as_str()
            .unwrap()
            .contains("FLASH_WRITE_VIOLATION")
    );

    let lethal = execute_tool(
        "panadiga_safety_check",
        &json!({ "address": "0xC000100C" }),
        Path::new("."),
    )
    .unwrap();
    assert_eq!(lethal["safe"], false);
    assert!(
        lethal["violations"][0]
            .as_str()
            .unwrap()
            .contains("LETHAL_REGISTER_VIOLATION")
    );

    let neg_volt = execute_tool(
        "panadiga_safety_check",
        &json!({ "voltage": -1.0 }),
        Path::new("."),
    )
    .unwrap();
    assert_eq!(neg_volt["safe"], false);
    assert!(
        neg_volt["violations"][0]
            .as_str()
            .unwrap()
            .contains("NEGATIVE_VOLTAGE_VIOLATION")
    );

    let upper_locked = execute_tool(
        "panadiga_safety_check",
        &json!({ "address": "0x84130000" }),
        Path::new("."),
    )
    .unwrap();
    assert_eq!(upper_locked["safe"], false);

    let upper_unlocked = execute_tool(
        "panadiga_safety_check",
        &json!({ "address": "0x84130000", "confirm_upper_nor": true }),
        Path::new("."),
    )
    .unwrap();
    assert_eq!(upper_unlocked["safe"], true);

    // 16 MiB raw offset >= 8 MiB must still be mapped to AM34_FLASH_BASE and blocked by default E05
    let raw_16mb_upper = execute_tool(
        "panadiga_safety_check",
        &json!({ "address": "0x00800000", "flash_size_bytes": 16_777_216 }),
        Path::new("."),
    )
    .unwrap();
    assert_eq!(raw_16mb_upper["safe"], false);
    assert!(
        raw_16mb_upper["violations"][0]
            .as_str()
            .unwrap()
            .contains("FLASH_WRITE_VIOLATION")
    );

    // Multi-byte span straddling 0xC000100C..+4 must fail with LETHAL_REGISTER_VIOLATION
    let span_lethal = execute_tool(
        "panadiga_safety_check",
        &json!({ "address": "0xC0001008", "length": 8 }),
        Path::new("."),
    )
    .unwrap();
    assert_eq!(span_lethal["safe"], false);
    assert!(
        span_lethal["violations"][0]
            .as_str()
            .unwrap()
            .contains("LETHAL_REGISTER_VIOLATION")
    );

    // 64-bit out-of-bus addresses (> u32::MAX) MUST fail closed with ADDRESS_OUT_OF_32BIT_BUS_RANGE
    let high_addr = execute_tool(
        "panadiga_safety_check",
        &json!({ "address": "0x1C000100C" }),
        Path::new("."),
    )
    .unwrap();
    assert_eq!(high_addr["safe"], false);
    assert!(
        high_addr["violations"][0]
            .as_str()
            .unwrap()
            .contains("ADDRESS_OUT_OF_32BIT_BUS_RANGE")
    );
}

#[test]
fn test_clean_nvram_rejects_in_place_and_sanitizes_copy() {
    let tmp = std::env::temp_dir().join(format!("panadiga_mcp_nvram_{}", std::process::id()));
    fs::create_dir_all(&tmp).unwrap();

    let in_path = tmp.join("flash_in.bin");
    let out_path = tmp.join("flash_out.bin");

    let mut flash = vec![0xA5u8; SPANSION_FLASH_SIZE_BYTES];
    let banner = b"Loader ver0.61 [06/03/06]";
    flash[0x0003_F000..0x0003_F000 + banner.len()].copy_from_slice(banner);
    flash[SPANSION_NVRAM_BASE_OFFSET..SPANSION_NVRAM_BASE_OFFSET + 8]
        .copy_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF, 0x01, 0xF1, 0xFF, 0xFF]);
    flash[SPANSION_NVRAM_BASE_OFFSET] = 0x11;
    fs::write(&in_path, &flash).unwrap();

    let rw_policy = McpSecurityPolicy {
        allow_file_write: true,
        ..McpSecurityPolicy::read_only()
    };

    let same_err = execute_tool_with_policy(
        "panadiga_clean_nvram",
        &json!({
            "input_file": "flash_in.bin",
            "output_file": "flash_in.bin"
        }),
        &tmp,
        &rw_policy,
    )
    .unwrap_err();
    assert!(
        same_err
            .to_string()
            .contains("Forensic Invariant Violation")
    );

    let clean_res = execute_tool_with_policy(
        "panadiga_clean_nvram",
        &json!({
            "input_file": "flash_in.bin",
            "output_file": "flash_out.bin"
        }),
        &tmp,
        &rw_policy,
    )
    .unwrap();
    assert_eq!(clean_res["status"], "success");
    assert_eq!(clean_res["sanitized_file_created"], true);
    assert_eq!(
        clean_res["ipl_bytes_checked"],
        SPANSION_BOOTLOADER_SIZE_BYTES
    );

    let cleaned_bytes = fs::read(&out_path).unwrap();
    assert_eq!(
        &cleaned_bytes[..SPANSION_BOOTLOADER_SIZE_BYTES],
        &flash[..SPANSION_BOOTLOADER_SIZE_BYTES]
    );
    assert!(
        cleaned_bytes[SPANSION_NVRAM_BASE_OFFSET..SPANSION_FLASH_SIZE_BYTES]
            .iter()
            .all(|&b| b == 0xFF)
    );

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_new_dev_tools_and_resources_prompts() {
    let catalog = execute_tool("panadiga_pico_catalog", &json!({}), Path::new(".")).unwrap();
    assert!(!catalog["pico_commands"].as_array().unwrap().is_empty());
    assert_eq!(catalog["pins"].as_array().unwrap().len(), 6);
    assert!(
        catalog["digaos_shell_commands"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v.as_str() == Some("secam"))
    );
    assert!(
        catalog["wire_frames"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v.as_str() == Some("@PICO_LIVE_MAP"))
    );

    let flash16_raw_upper = execute_tool(
        "panadiga_safety_check",
        &json!({ "address": "0x00800000", "flash_size_bytes": 16_777_216 }),
        Path::new("."),
    )
    .unwrap();
    assert_eq!(flash16_raw_upper["safe"], false);
    assert!(
        flash16_raw_upper["violations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v.as_str().unwrap_or("").contains("FLASH_WRITE_VIOLATION"))
    );

    let lethal_span = execute_tool(
        "panadiga_safety_check",
        &json!({ "address": "0xC0001008", "length": 8 }),
        Path::new("."),
    )
    .unwrap();
    assert_eq!(lethal_span["safe"], false);
    assert!(
        lethal_span["violations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v
                .as_str()
                .unwrap_or("")
                .contains("LETHAL_REGISTER_VIOLATION"))
    );

    let ghidra = execute_tool(
        "panadiga_ghidra_symbols",
        &json!({ "filter": "nvram" }),
        Path::new("."),
    )
    .unwrap();
    assert!(!ghidra["memory_blocks"].as_array().unwrap().is_empty());

    let res_invariants = resources::read_resource("panadiga://invariants", Path::new(".")).unwrap();
    let text = res_invariants["contents"][0]["text"].as_str().unwrap();
    assert!(text.contains("0x807F0000"));
    assert!(text.contains("p7501_never_power_pico"));
    assert!(text.contains("pin5_nsw5v_gp3_hiz_only"));
    assert!(!text.contains("pin6_never_power_pico"));
    let res_visuals =
        resources::read_resource("panadiga://visual-catalog", Path::new(".")).unwrap();
    let vis_manifest_text = res_visuals["contents"][0]["text"].as_str().unwrap();
    assert!(vis_manifest_text.contains("na_p62_zoom.png"));
    assert!(vis_manifest_text.len() <= resources::MAX_MCP_RESOURCE_BYTES);

    let large_doc = resources::read_resource(
        "panadiga://docs/pseudocode/EVIDENCIA_PSEUDOCODIGO_GHIDRA_MN103S.md",
        Path::new("."),
    )
    .unwrap();
    let large_doc_text = large_doc["contents"][0]["text"].as_str().unwrap();
    assert!(large_doc_text.len() <= resources::MAX_MCP_RESOURCE_BYTES);
    assert!(large_doc_text.contains("TRUNCATED AT 32 KiB"));
    let vis_search = execute_tool(
        "panadiga_search_visuals",
        &json!({ "query": "Q7514", "limit": 5 }),
        Path::new("."),
    )
    .unwrap();
    assert!(vis_search["matched"].as_u64().unwrap() >= 1);
    assert!(resources::read_resource("panadiga://docs/../../etc/passwd", Path::new(".")).is_err());

    let prompt =
        prompts::get_prompt("cddiag_p7501_capture", &json!({ "serial_port": "COM10" })).unwrap();
    assert!(
        prompt["messages"][0]["content"]["text"]
            .as_str()
            .unwrap()
            .contains("COM10")
    );

    let p7501_prompt =
        prompts::get_prompt("p7501_uart_diagnostics", &json!({ "serial_port": "COM10" })).unwrap();
    let p7501_text = p7501_prompt["messages"][0]["content"]["text"]
        .as_str()
        .unwrap();
    assert!(p7501_text.contains("COM10"));
    assert!(p7501_text.contains("P7501"));
}

#[test]
fn test_jsonrpc_stdio_protocol_and_capabilities() {
    let input = concat!(
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}\n",
        "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"panadiga_safety_check\",\"arguments\":{\"voltage\":5.0,\"address\":\"0x80000000\"}}}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"resources/list\"}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"prompts/list\"}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":6,\"method\":\"ping\"}\n"
    );
    let mut output = Vec::new();
    run_stdio_with_io(Cursor::new(input.as_bytes()), &mut output, Path::new(".")).unwrap();

    let text = String::from_utf8(output).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 6);

    let r1: Value = serde_json::from_str(lines[0]).unwrap();
    assert_eq!(r1["result"]["serverInfo"]["name"], "panadiga-mcp-server");
    assert!(r1["result"]["capabilities"]["resources"].is_object());
    assert!(r1["result"]["capabilities"]["prompts"].is_object());

    let r2: Value = serde_json::from_str(lines[1]).unwrap();
    assert_eq!(r2["result"]["tools"].as_array().unwrap().len(), 27);

    let r3: Value = serde_json::from_str(lines[2]).unwrap();
    let body = r3["result"]["content"][0]["text"].as_str().unwrap();
    assert!(body.contains("VOLTAGE_VIOLATION"));
    assert!(body.contains("FLASH_WRITE_VIOLATION"));

    let r4: Value = serde_json::from_str(lines[3]).unwrap();
    assert!(r4["result"]["resources"].as_array().unwrap().len() >= 5);

    let r5: Value = serde_json::from_str(lines[4]).unwrap();
    assert_eq!(r5["result"]["prompts"].as_array().unwrap().len(), 4);

    let r6: Value = serde_json::from_str(lines[5]).unwrap();
    assert_eq!(r6["id"], 6);

    let nested_crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let sym_res = resources::read_resource(
        "panadiga://symbols/eh50_ecb64_frm/MAIN3360NA",
        nested_crate_dir,
    )
    .expect("panadiga://symbols must resolve profiles from nested crates/panadiga-mcp dir");
    let sym_text = sym_res["contents"][0]["text"].as_str().unwrap();
    let sym_json: Value = serde_json::from_str(sym_text).unwrap();
    assert_eq!(sym_json["module"], "MAIN3360NA");
    assert!(!sym_json["functions"].as_array().unwrap().is_empty());
}

#[test]
fn test_mcp_containment_bounded_jsonrpc_docs_and_audit_chain() {
    use panadiga_mcp::{McpSecurityPolicy, policy, resources, run_stdio_with_io, workspace};

    let tmp = std::env::temp_dir().join(format!(
        "panadiga_mcp_containment_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(tmp.join("docs")).unwrap();
    std::fs::write(tmp.join("docs/safe.md"), "# Safe\n").unwrap();
    std::fs::write(tmp.join("docs/secret.json"), "{\"k\":1}").unwrap();

    // DOS reserved device names, UNC (including mixed '/\'), and NTFS ADS rejected BEFORE exists()
    for bad in [
        "CON",
        "CON .txt",
        "CON.txt",
        "NUL",
        "COM1",
        r"\\server\share\x",
        "//server/share/x",
        "/\\attacker\\share\\x",
        "\\/attacker/share/x",
        "docs/safe.md:ads",
    ] {
        assert!(
            workspace::resolve_workspace_path(&tmp, bad).is_err(),
            "must block '{bad}'"
        );
    }
    assert!(workspace::paths_refer_to_same_file(
        &tmp.join("docs/safe.md"),
        &tmp.join("docs/safe.md")
    ));

    // resolve_effective_workspace_for must NOT climb ancestors when workspace_root != "."
    let isolated_sub = tmp.join("sub_without_marker");
    std::fs::create_dir_all(&isolated_sub).unwrap();
    assert_eq!(
        workspace::resolve_effective_workspace_for(&isolated_sub, "docs"),
        isolated_sub
    );

    // panadiga://docs/ accepts .md and rejects non-.md/.txt
    assert!(resources::read_resource("panadiga://docs/safe.md", &tmp).is_ok());
    assert!(resources::read_resource("panadiga://docs/secret.json", &tmp).is_err());

    // Bounded JSON-RPC line rejects > 4 MiB line fail-closed
    let huge = vec![b' '; panadiga_mcp::MAX_MCP_JSONRPC_LINE_BYTES + 16];
    let mut out = Vec::new();
    assert!(run_stdio_with_io(Cursor::new(huge), &mut out, &tmp).is_err());

    // Hash-chained audit log produces linked prev_hash -> entry_hash records
    let audit = tmp.join("audit.jsonl");
    policy::append_audit_entry(
        Some(&audit),
        "panadiga_safety_check",
        &json!({"a": 1}),
        "ok",
        None,
    )
    .unwrap();
    policy::append_audit_entry(
        Some(&audit),
        "panadiga_safety_check",
        &json!({"a": 2}),
        "ok",
        Some("2"),
    )
    .unwrap();
    let log_text = std::fs::read_to_string(&audit).unwrap();
    let lines: Vec<Value> = log_text
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["prev_hash"].as_str().unwrap(), "0".repeat(64));
    assert_eq!(lines[1]["prev_hash"], lines[0]["entry_hash"]);

    // Tool result containing {"error": ...} sets isError: true and audits status = "error"
    let err_policy = McpSecurityPolicy {
        audit_log_path: Some(audit.clone()),
        ..McpSecurityPolicy::read_only()
    };
    let inspect_missing_req = json!({
        "jsonrpc": "2.0",
        "id": 99,
        "method": "tools/call",
        "params": {
            "name": "panadiga_inspect_hdd",
            "arguments": { "image_path": "docs/nonexistent.bin" }
        }
    });
    let err_resp = panadiga_mcp::handle_jsonrpc_line_with_policy(
        &inspect_missing_req.to_string(),
        &tmp,
        &err_policy,
    )
    .unwrap();
    assert_eq!(err_resp["result"]["isError"], true);
    let updated_log: Vec<Value> = std::fs::read_to_string(&audit)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .collect();
    assert_eq!(updated_log.len(), 3);
    assert_eq!(updated_log[2]["status"], "error");

    // Corrupted trailing JSONL line MUST fail closed on subsequent audited tools/call
    std::fs::OpenOptions::new()
        .append(true)
        .open(&audit)
        .and_then(|mut f| std::io::Write::write_all(&mut f, b"{corrupt_json\n"))
        .unwrap();
    let corrupt_req = json!({
        "jsonrpc": "2.0",
        "id": 100,
        "method": "tools/call",
        "params": { "name": "panadiga_safety_check", "arguments": {} }
    });
    let corrupt_resp =
        panadiga_mcp::handle_jsonrpc_line_with_policy(&corrupt_req.to_string(), &tmp, &err_policy)
            .unwrap();
    assert!(
        corrupt_resp["error"]["message"]
            .as_str()
            .unwrap_or("")
            .contains("MCP audit log failure")
    );

    let auth_missing_size = execute_tool(
        "panadiga_profiles_authorize",
        &json!({
            "model_id": "DMR-EH55",
            "capability": "nvram_sanitize_offline_cow",
            "has_eemul_f1_marker": true
        }),
        &tmp,
    )
    .unwrap();
    assert_eq!(auth_missing_size["allowed"], false);

    let auth_with_size = execute_tool(
        "panadiga_profiles_authorize",
        &json!({
            "model_id": "DMR-EH55",
            "capability": "nvram_sanitize_offline_cow",
            "dump_size_bytes": SPANSION_FLASH_SIZE_BYTES,
            "has_eemul_f1_marker": true
        }),
        &tmp,
    )
    .unwrap();
    assert_eq!(auth_with_size["allowed"], true);

    let _ = fs::remove_dir_all(&tmp);
}
