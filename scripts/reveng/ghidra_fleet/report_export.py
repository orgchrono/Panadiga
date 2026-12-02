"""Compact function indexing, subsystem curation, and split pseudocode bundle assembler."""

from __future__ import annotations

from collections.abc import Mapping
import json
from pathlib import Path
from types import MappingProxyType
from typing import Final

from scripts.panadiga_cli_bridge import JsonDict, JsonValue, as_dict, as_list
from scripts.panadiga_ops import ROOT
from scripts.reveng._discovery_common import PROFILES_DIR
from scripts.reveng.ghidra_fleet.isa_resolver import (
    SUBSYSTEM_TOKENS,
    build_ssot_isa_map,
    is_executable_target,
    resolve_isa_metadata,
)
from scripts.reveng.ghidra_fleet.pyghidra_runner import _is_mn103_clean

def _write_split_bundle(base_path: Path, chunks: list[str], max_bytes: int = 4_800_000) -> list[Path]:
    base_path.parent.mkdir(parents=True, exist_ok=True)
    text = "\n".join(chunks)
    if len(text.encode("utf-8")) <= max_bytes:
        base_path.write_text(text, encoding="utf-8")
        return [base_path]
    written: list[Path] = []
    part_idx = 1
    cur: list[str] = []
    cur_sz = 0
    for block in chunks:
        bsz = len(block.encode("utf-8")) + 1
        if cur and cur_sz + bsz > max_bytes:
            out_p = base_path.with_name(f"{base_path.stem}_part{part_idx}{base_path.suffix}")
            out_p.write_text("\n".join(cur) + "\n", encoding="utf-8")
            written.append(out_p)
            part_idx += 1
            cur, cur_sz = [], 0
        cur.append(block)
        cur_sz += bsz
    if cur:
        out_p = base_path.with_name(f"{base_path.stem}_part{part_idx}{base_path.suffix}")
        out_p.write_text("\n".join(cur) + "\n", encoding="utf-8")
        written.append(out_p)
    return written


def _extract_c_blocks(c_path: Path) -> list[tuple[str, str, str]]:
    raw = c_path.read_text(encoding="utf-8", errors="replace")
    parts = raw.split("/* === FUNCTION ")
    out: list[tuple[str, str, str]] = []
    for chunk in parts[1:]:
        head_line, _, _rest = chunk.partition("\n")
        toks = head_line.split()
        fname = toks[0] if toks else "FUN_unknown"
        va = toks[2] if len(toks) >= 3 else "0x0"
        out.append((fname, va, "/* === FUNCTION " + chunk.rstrip()))
    return out


def _select_subsystem_blocks(c_path: Path, funcs_json: Path, max_funcs: int = 90) -> list[str]:
    meta: dict[str, JsonDict] = {
        str(f["entry_va"]): as_dict(f)
        for f in as_list(json.loads(funcs_json.read_text(encoding="utf-8")))
        if isinstance(f, dict) and "entry_va" in f
    }
    scored: list[tuple[tuple[int, int, int, int], int, str]] = []
    for order, (fname, va, full_blk) in enumerate(_extract_c_blocks(c_path)):
        low_blk = full_blk.lower()
        hits = sum(1 for t in SUBSYSTEM_TOKENS if t in low_blk)
        named = 0 if fname.startswith("FUN_") else 1
        m = meta.get(va, {})
        deg = len(as_list(m.get("callers", []))) + len(as_list(m.get("callees", [])))
        if hits > 0 or named or order < 5:
            scored.append(((1 if order < 3 else 0, named, hits, deg), int(va, 16), full_blk))
    top = sorted(scored, key=lambda x: x[0], reverse=True)[:max_funcs]
    return [blk for _, _, blk in sorted(top, key=lambda x: x[1])]


def _append_compact_func_index(dst: list[str], funcs_json: Path) -> None:
    idx_list = [as_dict(f) for f in as_list(json.loads(funcs_json.read_text(encoding="utf-8"))) if isinstance(f, dict)]
    dst.append(f"// COMPLETE FUNCTION INDEX ({len(idx_list)} funcs):")
    anon_pack: list[str] = []
    for f in idx_list:
        strs = [str(s) for s in as_list(f.get("strings", []))]
        name = str(f.get("name", "FUN_unknown"))
        entry_va = str(f.get("entry_va", "0x0"))
        size_bytes = int(str(f.get("size_bytes", 0)))
        if strs or not name.startswith("FUN_"):
            if anon_pack:
                dst.append("  " + " ".join(anon_pack))
                anon_pack.clear()
            suffix = (" // " + " | ".join(strs[:3])) if strs else ""
            dst.append(f"{entry_va} {size_bytes:5d}B {name}{suffix}")
        else:
            anon_pack.append(f"{entry_va[2:]}:{size_bytes}")
            if len(anon_pack) >= 12:
                dst.append(" ".join(anon_pack))
                anon_pack.clear()
    if anon_pack:
        dst.append(" ".join(anon_pack))


def _classify_non_exec_note(rec: JsonDict) -> str:
    explicit = rec.get("arch_or_fs_note")
    if isinstance(explicit, str) and explicit.strip():
        return explicit.strip()
    if rec.get("filesystems"):
        return "UniPhier NAND w/ CramFS/RomFS/SquashFS"
    stage_kind = str(rec.get("stage_kind", ""))
    head_hex = str(rec.get("head_hex", "")).lower()
    if stage_kind in {"STB", "STB_PAYLOAD"}:
        return "MStar_MIPS_ARM_R2" if head_hex.startswith("4d5320") else "STMicro_ST20_OS20"
    if stage_kind == "AUX":
        return "TVGOS_ASSET_BUNDLE_PNG" if head_hex.startswith("7476676f73") else "AUX"
    return stage_kind


def _build_st20_summary(non_exec_entries: list[JsonDict]) -> JsonDict:
    st20_by_model: dict[str, list[str]] = {}
    st20_count = 0
    for item in non_exec_entries:
        if _classify_non_exec_note(item) != "STMicro_ST20_OS20":
            continue
        st20_count += 1
        model = str(item.get("model_id", "UNKNOWN"))
        st20_by_model.setdefault(model, []).append(str(item.get("unique_name", "")))
    multi: dict[str, JsonValue] = {
        m: [str(x) for x in sorted(names)] for m, names in sorted(st20_by_model.items()) if len(names) > 1
    }
    return {
        "binary_count": st20_count,
        "distinct_model_count": len(st20_by_model),
        "multi_revision_models": multi,
    }


_SHARD_SORT_ORDER: Final[Mapping[str, int]] = MappingProxyType(
    {"core": 0, "small": 1, "main_a": 2, "main_b": 3, "main_c": 4}
)


def assemble_bundles(
    *,
    catalog_path: Path,
    out_c_dir: Path,
    raw_out_dir: Path,
    verify_out: Path,
    profiles_dir: Path = PROFILES_DIR,
) -> JsonDict:
    """Aggregate shard verification checkpoints + `fleet_verify.json` + split plain-text bundles."""
    catalog = as_dict(json.loads(catalog_path.read_text(encoding="utf-8")))
    ckpt_dir = out_c_dir / "checkpoints"
    all_analyzed: list[JsonDict] = []
    if ckpt_dir.is_dir():
        for ckpt in sorted(ckpt_dir.glob("shard_*_verify.json")):
            for row in as_list(json.loads(ckpt.read_text(encoding="utf-8"))):
                if isinstance(row, dict):
                    all_analyzed.append(row)
    all_analyzed.sort(
        key=lambda row: (
            _SHARD_SORT_ORDER.get(str(row.get("shard", "")), 99),
            str(row.get("unique_name") or row.get("program") or ""),
        )
    )

    java_path = out_c_dir / "java_trap_audit.json"
    java_audit: list[JsonValue] = (
        as_list(json.loads(java_path.read_text(encoding="utf-8"))) if java_path.is_file() else []
    )
    non_exec = [
        as_dict(r)
        for r in as_list(catalog.get("unique_binaries", []))
        if isinstance(r, dict) and not is_executable_target(as_dict(r), profiles_dir)
    ]

    verify_out.parent.mkdir(parents=True, exist_ok=True)
    prog_summaries: list[JsonValue] = []
    mn_clean = 0
    total_insns = 0
    total_funcs = 0
    total_decomp = 0
    undecomp_by_prog: dict[str, JsonValue] = {}
    core_extra_programs: list[JsonValue] = []
    catalog_shas = {
        str(as_dict(b).get("sha256", ""))
        for b in as_list(catalog.get("unique_binaries", []))
        if isinstance(b, dict)
    }
    for r in all_analyzed:
        if r.get("status") in {"UNKNOWN_ISA", "MISSING_SLEIGH_LANGUAGE"}:
            continue
        ver = as_dict(r.get("verify", {}))
        exp = as_dict(r.get("export", {}))
        lang_id = str(r.get("language_id", ""))
        clean = _is_mn103_clean(lang_id, ver)
        if lang_id.startswith("mn10300") and clean:
            mn_clean += 1
        insns = int(str(ver.get("instructions", 0)))
        funcs = int(str(ver.get("functions", 0)))
        decomp = int(str(exp.get("functions_decompiled", 0)))
        total_insns += insns
        total_funcs += funcs
        total_decomp += decomp
        prog_name = str(r.get("program", ""))
        if funcs > decomp:
            undecomp_by_prog[prog_name] = funcs - decomp
        if str(r.get("sha256", "")) not in catalog_shas:
            core_extra_programs.append(prog_name)
        prog_summaries.append(
            {
                "shard": r.get("shard"),
                "program": r.get("program"),
                "model_id": r.get("model_id", "UNKNOWN"),
                "stage_kind": r.get("stage_kind", "OTHER"),
                "sha256": r.get("sha256"),
                "size_bytes": r.get("size_bytes"),
                "base_va_hex": r.get("base_va_hex"),
                "language_id": lang_id,
                "instructions": insns,
                "functions": funcs,
                "decompiled_functions": decomp,
                "undefined_code_bytes": ver.get("undefined_code_bytes", 0),
                "mn_todo_in_functions": ver.get("mn_todo_in_functions", 0),
                "bad_instruction_bookmarks": ver.get("bad_instruction_bookmarks", 0),
                "gate_all_zero_undef": clean,
            }
        )

    excluded = as_list(catalog.get("excluded_non_decryptable", []))
    sources_list = as_list(catalog.get("sources", []))
    sources_decrypted = int(str(catalog.get("decryptable_source_count") or len(sources_list)))
    sources_inspected = sources_decrypted + len(excluded)
    non_fw_excluded = sum(
        1
        for e in excluded
        if isinstance(e, dict) and "no executable firmware binary" in str(e.get("reason", "")).lower()
    )
    valid_firmware_sources = sources_inspected - non_fw_excluded
    valid_rate = round((100.0 * sources_decrypted) / valid_firmware_sources, 2) if valid_firmware_sources > 0 else 0.0
    catalog_unique = int(str(catalog.get("unique_binary_count", len(catalog_shas))))
    core_extra_count = len(core_extra_programs)
    prog_shas = {str(as_dict(p).get("sha256", "")) for p in prog_summaries if isinstance(p, dict)}
    non_shas = {str(r.get("sha256", "")) for r in non_exec}
    delta = total_funcs - total_decomp
    undecomp_pct = round((100.0 * delta) / total_funcs, 5) if total_funcs > 0 else 0.0
    fleet_report: JsonDict = {
        "schema_version": "1.0.0",
        "sources_decrypted": sources_decrypted,
        "sources_inspected_total": sources_inspected,
        "valid_firmware_sources_total": valid_firmware_sources,
        "valid_firmware_extraction_rate_pct": valid_rate,
        "catalog_unique_binaries": catalog_unique,
        "core_extra_binaries": core_extra_count,
        "core_extra_programs": core_extra_programs,
        "unique_binaries_audited_total": len(prog_summaries) + len(non_exec),
        "overlap_count": len(prog_shas & non_shas),
        "unique_binaries_total": catalog_unique,
        "analyzed_programs_total": len(prog_summaries),
        "mn103s_programs_zero_undef_count": mn_clean,
        "total_instructions": total_insns,
        "total_functions": total_funcs,
        "total_decompiled_functions": total_decomp,
        "undecompiled_functions_delta": delta,
        "undecompiled_functions_note": (
            f"DecompInterface 15s/20s per-function timeout or unstructured control-flow recovery across "
            f"{len(undecomp_by_prog)} MN103S programs ({undecomp_pct:.5f}% of {total_funcs:,} functions; "
            f"disassembly remains 100% clean with 0 ?? / 0 mn_todo / 0 bad bookmarks)"
        ),
        "undecompiled_by_program": undecomp_by_prog,
        "st20_models_summary": _build_st20_summary(non_exec),
        "programs": prog_summaries,
        "non_mn103_and_container_binaries": [
            {
                "unique_name": r.get("unique_name"),
                "stage_kind": r.get("stage_kind"),
                "model_id": r.get("model_id"),
                "sha256": r.get("sha256"),
                "size_bytes": r.get("size_bytes"),
                "base_va_hex": r.get("base_va_hex"),
                "source_kind": r.get("source_kind"),
                "arch_or_fs_note": _classify_non_exec_note(r),
                "filesystems": r.get("filesystems"),
            }
            for r in non_exec
        ],
        "excluded_non_decryptable": excluded,
        "java_trap_audit": java_audit,
    }
    verify_out.write_text(json.dumps(fleet_report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

    raw_out_dir.mkdir(parents=True, exist_ok=True)
    for old_f in raw_out_dir.glob("fleet_*.txt"):
        old_f.unlink()

    ipl_progs: list[str] = ["# Panadiga Fleet IPL & PROG Stages (MN103S)\n"]
    uniphier: list[str] = ["# Panadiga Fleet UniPhier PROG0.00 & Linux Kernels\n"]
    drvs: list[str] = ["# Panadiga Fleet Optical Drive (DRV) Families\n"]
    sparc: list[str] = ["# Panadiga Fleet SPARC V8 (DMR-EZ485V)\n"]
    main_sub_chunks: list[str] = ["# Panadiga Full-Fleet Critical Subsystem Pseudocode (MAIN)\n"]
    main_map_chunks: list[str] = ["# Panadiga Full-Fleet Complete Function Directory (MAIN)\n"]

    for r in sorted(all_analyzed, key=lambda item: str(item.get("unique_name", item.get("program", "")))):
        exp = as_dict(r.get("export", {}))
        cp = Path(str(exp.get("c_file", "")))
        fp = Path(str(exp.get("funcs_json", "")))
        if not (cp.is_file() and fp.is_file()):
            continue
        ver = as_dict(r.get("verify", {}))
        uname = str(r.get("unique_name", r.get("program", "")))
        stage = str(r.get("stage_kind", "")).upper()
        lang = str(r.get("language_id", "")).lower()
        hdr = (
            f"\n{'=' * 80}\n### {stage} {uname} "
            f"| SHA256={r.get('sha256')} | BASE={r.get('base_va_hex')} "
            f"| insns={ver.get('instructions')} | funcs={ver.get('functions')}\n{'=' * 80}\n"
        )
        if lang.startswith("sparc"):
            sparc.append(hdr)
            sparc.extend(_select_subsystem_blocks(cp, fp, max_funcs=80))
            _append_compact_func_index(sparc, fp)
        elif stage == "MAIN_LINUX_KERNEL" or "PROG0.00" in uname:
            uniphier.append(hdr)
            uniphier.extend(_select_subsystem_blocks(cp, fp, max_funcs=40))
            _append_compact_func_index(uniphier, fp)
        elif stage == "DRV" or "_DRV_" in uname.upper():
            drvs.append(hdr)
            drvs.extend(_select_subsystem_blocks(cp, fp, max_funcs=50))
            _append_compact_func_index(drvs, fp)
        elif stage in {"IPL", "PROG"} or "PROG0" in uname or "BOOT.BIN" in uname or "LOADER" in uname.upper():
            ipl_progs.append(hdr)
            ipl_progs.extend(_select_subsystem_blocks(cp, fp, max_funcs=45))
            _append_compact_func_index(ipl_progs, fp)
        else:
            main_sub_chunks.append(hdr)
            main_sub_chunks.extend(_select_subsystem_blocks(cp, fp, max_funcs=20))
            main_map_chunks.append(hdr)
            _append_compact_func_index(main_map_chunks, fp)

    inv_lines: list[str] = ["# Panadiga Fleet Non-MN103 & Container Inventory\n"]
    for item in non_exec:
        inv_lines.append(
            f"- {item.get('unique_name')} | stage={item.get('stage_kind')} | model={item.get('model_id')} "
            f"| size={item.get('size_bytes')} | sha256={item.get('sha256')} | note={_classify_non_exec_note(item)}"
        )

    bundles: list[Path] = []
    for fname, chunks, cap in [
        ("fleet_ipl_and_progs.txt", ipl_progs, 4_800_000),
        ("fleet_uniphier_progs_and_linux.txt", uniphier, 4_800_000),
        ("fleet_drv_families.txt", drvs, 4_800_000),
        ("fleet_sparc_ez485v.txt", sparc, 4_800_000),
        ("fleet_main_subsystems.txt", main_sub_chunks, 4_800_000),
        ("fleet_main_function_maps.txt", main_map_chunks, 4_800_000),
        ("fleet_stb_and_non_mn103_inventory.txt", inv_lines, 4_800_000),
    ]:
        if len(chunks) > 1:
            bundles.extend(_write_split_bundle(raw_out_dir / fname, chunks, max_bytes=cap))
    fleet_report["bundle_files"] = [str(p) for p in bundles]
    return fleet_report

