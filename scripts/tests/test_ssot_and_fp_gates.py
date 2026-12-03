"""Live and synthetic negative tests for SSOT, zero-panic, FP, and blob hygiene gates."""

from __future__ import annotations

from pathlib import Path

from scripts.panadiga_ops import ROOT
from scripts.validate_ssot_and_fp import (
    check_ipc_wire_contract_parity,
    check_prod_rust_zero_expect,
    check_prod_rust_zero_panic_macros,
    check_prod_rust_zero_todo_unimplemented,
    check_prod_rust_zero_unwrap,
    check_python_no_unsafe_exec,
    check_tracked_large_blobs,
    check_ts_no_oop_classes,
    main as validate_ssot_main,
    run_ssot_and_fp_audit,
)


def test_live_repo_passes_all_ssot_and_fp_gates() -> None:
    report = run_ssot_and_fp_audit(ROOT)
    failures = {k: v for k, v in report.items() if v}
    assert failures == {}, f"SSOT/FP gate violations on live workspace: {failures}"
    assert validate_ssot_main(["--root", str(ROOT), "--check"]) == 0


def test_negative_guards_catch_unwrap_panic_blob_oop_and_unsafe_python(tmp_path: Path) -> None:
    bad_rs = tmp_path / "crates" / "demo" / "src" / "lib.rs"
    bad_rs.parent.mkdir(parents=True)
    bad_rs.write_text(
        "pub fn broken(x: Option<u8>) -> u8 { x." + "unwrap() }\n",
        encoding="utf-8",
    )
    bad_expect_rs = tmp_path / "crates" / "demo" / "src" / "expect_fail.rs"
    bad_expect_rs.write_text(
        "pub fn broken_expect(x: Option<u8>) -> u8 { x." + 'expect("boom") }\n',
        encoding="utf-8",
    )
    bad_panic_rs = tmp_path / "crates" / "demo" / "src" / "boom.rs"
    bad_panic_rs.write_text(
        "pub fn crash() { " + "pan" + 'ic!("boom"); }\n',
        encoding="utf-8",
    )
    bad_unreach_rs = tmp_path / "crates" / "demo" / "src" / "unreach.rs"
    bad_unreach_rs.write_text(
        "pub fn impossible() { " + "unreach" + "able!(); }\n",
        encoding="utf-8",
    )
    assert len(check_prod_rust_zero_unwrap(tmp_path)) == 1
    assert len(check_prod_rust_zero_expect(tmp_path)) == 1
    assert len(check_prod_rust_zero_panic_macros(tmp_path)) == 2

    bad_ts = tmp_path / "apps" / "desktop" / "src" / "DemoService.ts"
    bad_ts.parent.mkdir(parents=True)
    bad_ts.write_text("export " + "class DemoController {}\n", encoding="utf-8")
    assert len(check_ts_no_oop_classes(tmp_path)) == 1

    bad_py = tmp_path / "scripts" / "danger.py"
    bad_py.parent.mkdir(parents=True)
    bad_py.write_text(
        "def run() -> None:\n    sub_call('ls', shel" + "l=True)\n",
        encoding="utf-8",
    )
    bad_tools_py = tmp_path / "tools" / "danger_tool.py"
    bad_tools_py.parent.mkdir(parents=True)
    bad_tools_py.write_text(
        "def run() -> None:\n    ev" + "al('1')\n",
        encoding="utf-8",
    )
    assert len(check_python_no_unsafe_exec(tmp_path)) == 2

    big_blob = tmp_path / "assets" / "oversized_dump.bin"
    big_blob.parent.mkdir(parents=True)
    with big_blob.open("wb") as fh:
        fh.seek(1_048_576)
        fh.write(b"\x00")
    assert len(check_tracked_large_blobs(tmp_path, tracked_files=("assets/oversized_dump.bin",))) == 1


def test_scanner_tracks_cfg_test_items_and_mid_filename_test_substrings(tmp_path: Path) -> None:
    src_dir = tmp_path / "crates" / "demo" / "src"
    src_dir.mkdir(parents=True)

    # 1) Prod code placed AFTER `#[cfg(test)] mod tests;` or multi-line `#[cfg(test)] fn` must be scanned
    after_cfg = src_dir / "post_cfg_test.rs"
    after_cfg.write_text(
        "\n".join(
            [
                "#[cfg(test)]",
                "mod tests;",
                "#[cfg(test)]",
                "use std::collections::BTreeMap;",
                "#[cfg(test)]",
                "#[allow(unused)]",
                "fn test_helper(",
                "    input: Option<u8>,",
                ") -> u8 {",
                "    input." + "unwrap()",
                "}",
                "pub fn prod_after_cfg(v: Option<u8>) -> u8 {",
                "    v." + "unwrap()",
                "}",
                "#[cfg(test)]",
                "mod inline_tests {",
                "    fn ok_in_test() -> u8 { Some(1)." + "unwrap() }",
                "}",
            ]
        )
        + "\n",
        encoding="utf-8",
    )

    # 2) Prod file containing `test_` in the middle of its name (not prefixed `test_`) must STILL be scanned
    mid_name = src_dir / "latest_test_helper.rs"
    mid_name.write_text(
        "pub fn broken_mid_name(v: Option<u8>) -> u8 { v." + "unwrap() }\n",
        encoding="utf-8",
    )

    unwrap_hits = check_prod_rust_zero_unwrap(tmp_path)
    assert len(unwrap_hits) == 2, f"Expected 2 hits (prod_after_cfg + latest_test_helper), got: {unwrap_hits}"
    assert any("post_cfg_test.rs:13:" in h for h in unwrap_hits), unwrap_hits
    assert any("latest_test_helper.rs:1:" in h for h in unwrap_hits), unwrap_hits


def test_negative_ipc_wire_parity_catches_field_mismatch_and_bad_mocks(tmp_path: Path) -> None:
    rs_file = tmp_path / "crates/panadiga-core/src/re/unbrick_sd_kit/fat16_builder/mod.rs"
    rs_file.parent.mkdir(parents=True)
    rs_file.write_text(
        "pub struct Fat16PlacedFileReport {\n    pub name_8_3: String,\n    pub cluster_count: usize,\n}\n",
        encoding="utf-8",
    )
    ts_file = tmp_path / "apps/desktop/src/models/unbrick/sdCardCreator.ts"
    ts_file.parent.mkdir(parents=True)
    ts_file.write_text(
        "export interface Fat16PlacedFileReport {\n  readonly name_8_3: string;\n  readonly sector_count: number;\n}\n",
        encoding="utf-8",
    )
    mock_file = tmp_path / "apps/desktop/src/test/mocks/mockUnbrickHandlers.ts"
    mock_file.parent.mkdir(parents=True)
    mock_file.write_text(
        "drive_role: 'SdCard',\nconst g = req.target_hdd_gb;\ncase 'flash_sd_recovery_card_command': {\n  files: [{ sector_count: 512 }],\n  emu_gate: {},\n}\n",
        encoding="utf-8",
    )
    hits = check_ipc_wire_contract_parity(tmp_path)
    assert any("missing Rust fields ['cluster_count']" in h for h in hits), hits
    assert any("required fields absent in Rust ['sector_count']" in h for h in hits), hits
    assert any("SdCard" in h for h in hits), hits
    assert any("target_hdd_gb" in h for h in hits), hits
    assert any("stale 'sector_count'" in h for h in hits), hits


def test_zero_todo_unimplemented_and_expect_cap_overflow(tmp_path: Path) -> None:
    incomplete_rs = tmp_path / "crates" / "panadiga-core" / "src" / "ssot" / "pico_header" / "tables_gen.rs"
    incomplete_rs.parent.mkdir(parents=True)
    incomplete_rs.write_text("pub fn bad() { " + "to" + "do!(\"missing\"); }\n", encoding="utf-8")

    build_rs = tmp_path / "crates" / "panadiga-core" / "build.rs"
    build_rs.write_text("fn main() { " + "unimplem" + "ented!(); }\n", encoding="utf-8")

    todo_hits = check_prod_rust_zero_todo_unimplemented(tmp_path)
    assert len(todo_hits) == 2, todo_hits
    assert any("tables_gen.rs" in h for h in todo_hits), todo_hits
    assert any("build.rs" in h for h in todo_hits), todo_hits

    capped_rs = tmp_path / "apps" / "desktop" / "src-tauri" / "src" / "lib.rs"
    capped_rs.parent.mkdir(parents=True)
    capped_rs.write_text(
        "\n".join(
            [
                "pub fn f1(x: Option<u8>) -> u8 { x." + 'expect("cap1") }',
                "pub fn f2(x: Option<u8>) -> u8 { x." + 'expect("overflow") }',
            ]
        )
        + "\n",
        encoding="utf-8",
    )
    cap_hits = check_prod_rust_zero_expect(tmp_path)
    assert len(cap_hits) == 1, cap_hits
    assert "exceeds cap 1" in cap_hits[0]


def test_kotlin_bridge_and_guard_parity_passes_repo_and_catches_drift(tmp_path: Path) -> None:
    from scripts.ipc_kotlin_parity import check_kotlin_bridge_and_guard_parity

    assert check_kotlin_bridge_and_guard_parity(ROOT) == ()

    guard_rel = Path(
        "apps/desktop/src-tauri/gen/android/app/src/main/java/com/panasonic/diga/engineering/AndroidPicoGuard.kt"
    )
    (tmp_path / guard_rel).parent.mkdir(parents=True, exist_ok=True)
    (tmp_path / guard_rel).write_text("private val ALLOWED_PICO_COMMAND_HEADS = setOf(\"STATUS\")\n", encoding="utf-8")
    hits = check_kotlin_bridge_and_guard_parity(tmp_path)
    assert any("missing required 3-way Kotlin parity file" in h for h in hits), hits


def test_validate_ssot_and_fp_reports_ratchet_allowlist_totals() -> None:
    import contextlib
    import io
    import json
    from scripts.validate_ssot_and_fp import (
        PROD_EXPECT_ALLOWLIST,
        PROD_PANIC_MACRO_ALLOWLIST,
        main as ssot_main,
        summarize_ratchet_allowlists,
    )

    summary = summarize_ratchet_allowlists()
    assert summary["expect_budget"] == sum(PROD_EXPECT_ALLOWLIST.values())
    assert summary["panic_macro_budget"] == sum(PROD_PANIC_MACRO_ALLOWLIST.values())

    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        rc = ssot_main(["--root", str(ROOT), "--json"])
    assert rc == 0
    payload = json.loads(buf.getvalue())
    assert payload["ratchet_allowlists"] == summary


def test_ipc_wire_parity_parses_many_struct_attrs_and_detects_enum_drift() -> None:
    from scripts.ipc_wire_parity import (
        _extract_rust_enum_wire_variants,
        _extract_rust_wire_fields,
        _extract_ts_union_enum_values,
    )

    rust_src = """
/// line 1
/// line 2
/// line 3
/// line 4
/// line 5
/// line 6
/// line 7
#[derive(Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ManyAttrDto {
    pub first_field: u32,
    pub second_field: String,
}
"""
    assert _extract_rust_wire_fields(rust_src, "ManyAttrDto") == {"firstField", "secondField"}

    enum_rs = """
#[derive(Debug, Clone, Serialize)]
pub enum PicoArchitecture {
    Rp2040,
    Rp2350,
    Bootloader,
    Unknown,
}
"""
    enum_ts = "export type PicoArchitecture = 'Rp2040' | 'Rp2350' | 'Unknown';"
    rs_vars = _extract_rust_enum_wire_variants(enum_rs, "PicoArchitecture")
    ts_vars = _extract_ts_union_enum_values(enum_ts, "PicoArchitecture")
    assert rs_vars == {"Rp2040", "Rp2350", "Bootloader", "Unknown"}
    assert ts_vars == {"Rp2040", "Rp2350", "Unknown"}
    assert (rs_vars - ts_vars) == {"Bootloader"}


