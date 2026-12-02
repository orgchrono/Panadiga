"""Deterministic exporter for `profiles/forensic_atlas/ghidra_binary_maps.json` (100% catalog & Ghidra coverage)."""

from __future__ import annotations

from collections.abc import Mapping
import hashlib
import json
from pathlib import Path
from types import MappingProxyType
from typing import Final, cast

from scripts.panadiga_cli_bridge import JsonDict, JsonValue, as_dict, as_list
from scripts.panadiga_ops import ROOT

BINARY_MAPS_JSON_REL: Final[Path] = Path("profiles") / "forensic_atlas" / "ghidra_binary_maps.json"

_NON_EXEC_REASON_BY_NOTE: Final[Mapping[str, str]] = MappingProxyType(
    {
        "MStar_MIPS_ARM_R2": "MSTAR_PROPRIETARY_STB_CONTAINER",
        "STMicro_ST20_OS20": "STMICRO_ST20_OS20_PAYLOAD",
        "UniPhier NAND w/ CramFS/RomFS/SquashFS": "UNIPHIER_NAND_FILESYSTEM_CONTAINER",
        "TVGOS_ASSET_BUNDLE_PNG": "TVGOS_ASSET_BUNDLE_PNG",
    }
)


def _opt_dict(val: object) -> JsonDict:
    return as_dict(val) if isinstance(val, dict) else {}


def _opt_hex_str(val: object) -> str | None:
    if isinstance(val, str) and val.strip():
        return val.strip().replace("_", "")
    return None


def _normalize_program_id(raw_name: str, existing: set[str]) -> str:
    stem = raw_name.lstrip("/").strip()
    if stem.lower().endswith(".bin"):
        stem = stem[:-4]
    candidate = stem or "unknown_program"
    suffix = 2
    while candidate in existing:
        candidate = f"{stem}_{suffix}"
        suffix += 1
    existing.add(candidate)
    return candidate


def _infer_non_executable_reason(rec: JsonDict) -> str:
    note = str(rec.get("arch_or_fs_note", "")).strip()
    if note in _NON_EXEC_REASON_BY_NOTE:
        return _NON_EXEC_REASON_BY_NOTE[note]
    stage = str(rec.get("stage_kind", "")).strip().upper()
    source_kind = str(rec.get("source_kind", "")).strip().upper()
    name = str(rec.get("unique_name", "")).upper()
    if stage == "NOR_FULL":
        return "NOR_FULL_COMPOSITE_DUMP"
    if stage == "MAIN_LINUX_NAND" or rec.get("filesystems"):
        return "UNIPHIER_NAND_FILESYSTEM_CONTAINER"
    if "DEV.BIN" in name or stage == "DEV_DATA":
        return "DEV_CALIBRATION_DATA"
    if "DRV" in stage and "EDGE" in source_kind:
        return "OPTICAL_DRIVE_HEADER_PAYLOAD"
    if stage == "STB":
        return "MSTAR_PROPRIETARY_STB_CONTAINER" if "RAW" in source_kind else "STMICRO_ST20_OS20_PAYLOAD"
    return f"NON_EXECUTABLE_{stage or 'CONTAINER'}"


def _build_ssot_lookups(
    root: Path,
) -> tuple[dict[str, str], dict[str, JsonDict], dict[str, tuple[str, JsonDict]], dict[str, str]]:
    trains: dict[str, JsonDict] = {}
    sha_to_train: dict[str, str] = {}
    sha_to_main_build: dict[str, tuple[str, JsonDict]] = {}
    for p in sorted((root / "profiles" / "firmware_trains").glob("*.json")):
        tr = as_dict(json.loads(p.read_text(encoding="utf-8")))
        tid = str(tr.get("id", p.stem))
        trains[tid] = tr
        prog_spec = _opt_dict(tr.get("prog_sata_bridge_reset_spec"))
        for k in ("orig_sha256", "patched_sha256"):
            s = prog_spec.get(k)
            if isinstance(s, str) and len(s) == 64:
                sha_to_train.setdefault(s.lower(), tid)
        nor_spec = _opt_dict(tr.get("nor_loader_sata_bridge_reset_spec"))
        for k in ("nor_dump_repaired_sha256", "nor_sata300ms_sha256"):
            s = nor_spec.get(k)
            if isinstance(s, str) and len(s) == 64:
                sha_to_train.setdefault(s.lower(), tid)
        crypto_spec = _opt_dict(tr.get("nor_crypto_anchors"))
        s_rt = crypto_spec.get("verified_full_roundtrip_sha256")
        if isinstance(s_rt, str) and len(s_rt) == 64:
            sha_to_train.setdefault(s_rt.lower(), tid)
        for mb_val in as_list(tr.get("main_builds", [])):
            if not isinstance(mb_val, dict):
                continue
            mb = as_dict(mb_val)
            for k in ("unpacked_sha256", "patched_unpacked_sha256"):
                ms = mb.get(k)
                if isinstance(ms, str) and len(ms) == 64:
                    sha_to_train[ms.lower()] = tid
                    sha_to_main_build[ms.lower()] = (tid, mb)

    model_to_train: dict[str, str] = {}
    for p in sorted((root / "profiles" / "models").glob("*.json")):
        m = as_dict(json.loads(p.read_text(encoding="utf-8")))
        tref = m.get("train_ref")
        if not isinstance(tref, str) or tref not in trains:
            continue
        mid = str(m.get("model_id", "")).strip().upper()
        if mid:
            model_to_train.setdefault(mid, tref)
        for al in as_list(m.get("exact_aliases", [])):
            if isinstance(al, str) and al.strip():
                model_to_train.setdefault(al.strip().upper(), tref)
    return model_to_train, trains, sha_to_main_build, sha_to_train


def _capabilities_from_train_and_stage(
    *,
    sha: str,
    stage_kind: str,
    base_va_hex: str,
    train: JsonDict | None,
    main_build: JsonDict | None,
) -> JsonDict:
    caps: JsonDict = {}
    if main_build is not None:
        sata = _opt_dict(main_build.get("sata_bridge_reset_spec"))
        sata_site = _opt_dict(sata.get("site"))
        if isinstance(sata_site.get("va"), str):
            caps["sata_reset_wait_va"] = _opt_hex_str(sata_site["va"])
        fmu = _opt_dict(main_build.get("fmu_devinfo_site"))
        if isinstance(fmu.get("va"), str):
            caps["region_devinfo_va"] = _opt_hex_str(fmu["va"])
        if isinstance(main_build.get("native_bgo_detect_va"), str):
            caps["bgo_layout_table_va"] = _opt_hex_str(main_build["native_bgo_detect_va"])
        if isinstance(main_build.get("native_bgo_flash_base_va"), str):
            caps["bgo_partition_base"] = _opt_hex_str(main_build["native_bgo_flash_base_va"])

    if train is not None:
        syms = _opt_dict(train.get("symbols"))
        bgo_nat = _opt_dict(train.get("bgo_native_spec"))
        bgo_ret = _opt_dict(train.get("bgo_retarget_spec"))
        digadiag = _opt_dict(train.get("digadiag_spec"))
        if stage_kind == "PROG":
            if "bgo_layout_table_va" not in caps and bgo_nat.get("bgo_table_offset") and base_va_hex != "0x00000000":
                off = int(str(bgo_nat["bgo_table_offset"]).replace("_", ""), 16)
                base_u = int(base_va_hex.replace("_", ""), 16)
                caps["bgo_layout_table_va"] = f"0x{(base_u + off):08X}"
            if "bgo_partition_base" not in caps and isinstance(bgo_nat.get("detect_flash_base"), str):
                caps["bgo_partition_base"] = _opt_hex_str(bgo_nat["detect_flash_base"])
            if "bgo_partition_base" not in caps and isinstance(bgo_ret.get("detect_flash_base"), str):
                caps["bgo_partition_base"] = _opt_hex_str(bgo_ret["detect_flash_base"])
            if isinstance(digadiag.get("panamon1_entry_va"), str):
                caps["panamon1_slack_va"] = _opt_hex_str(digadiag["panamon1_entry_va"])
            prog_rst = _opt_dict(train.get("prog_sata_bridge_reset_spec"))
            prog_site = _opt_dict(prog_rst.get("site"))
            if "sata_reset_wait_va" not in caps and isinstance(prog_site.get("va"), str):
                caps["sata_reset_wait_va"] = _opt_hex_str(prog_site["va"])
        elif stage_kind in {"IPL", "CORE", "NOR_FULL"}:
            anchors = _opt_dict(train.get("nor_crypto_anchors"))
            if stage_kind == "CORE" and isinstance(anchors.get("sbox_256b_va"), str):
                caps["feistel_sbox_vas"] = [_opt_hex_str(anchors["sbox_256b_va"])]
            elif stage_kind == "NOR_FULL" and isinstance(anchors.get("sbox_256b_nor_offset"), str):
                off = int(str(anchors["sbox_256b_nor_offset"]).replace("_", ""), 16)
                base_u = int(base_va_hex.replace("_", ""), 16)
                caps["feistel_sbox_vas"] = [f"0x{(base_u + off):08X}"]
            if "sbox_va" in syms and "feistel_sbox_vas" not in caps and stage_kind != "MAIN":
                caps["feistel_sbox_vas"] = [_opt_hex_str(syms["sbox_va"])]
        if stage_kind == "DRV" and isinstance(syms.get("cli_table_va"), str):
            caps["cli_table_va"] = _opt_hex_str(syms["cli_table_va"])
            cnt = syms.get("cli_command_count")
            if isinstance(cnt, int):
                caps["cli_command_count"] = int(cnt)

    if isinstance(caps.get("feistel_sbox_vas"), list):
        caps["feistel_sbox_vas"] = [v for v in cast(list[object], caps["feistel_sbox_vas"]) if isinstance(v, str)]
        if not caps["feistel_sbox_vas"]:
            caps.pop("feistel_sbox_vas")
    _ = sha
    return {k: v for k, v in caps.items() if v is not None}


def collect_binary_maps(root: Path = ROOT) -> JsonDict:
    """Build deterministic schema-validated `GhidraFleetBinaryMapBundle` from SSOT & `fleet_verify.json`."""
    fleet_path = root / "docs" / "audits" / "zero_undef" / "fleet_verify.json"
    fleet = as_dict(json.loads(fleet_path.read_text(encoding="utf-8"))) if fleet_path.is_file() else {}
    model_to_train, trains, sha_to_main_build, sha_to_train = _build_ssot_lookups(root)

    seen_shas: set[str] = set()
    used_ids: set[str] = set()
    entries: list[JsonValue] = []
    analyzed_exec = 0
    mn_clean = 0
    non_exec = 0

    for p in as_list(fleet.get("programs", [])):
        if not isinstance(p, dict):
            continue
        sha = str(p.get("sha256", "")).strip().lower()
        if not sha or sha in seen_shas:
            continue
        seen_shas.add(sha)
        raw_prog = str(p.get("program", ""))
        model_id = str(p.get("model_id", "UNKNOWN"))
        stage_kind = str(p.get("stage_kind", "OTHER"))
        base_va_hex = str(p.get("base_va_hex", "0x00000000"))
        lang_id = p.get("language_id")
        lang_str = str(lang_id) if isinstance(lang_id, str) and lang_id else None
        gate_clean = bool(p.get("gate_all_zero_undef", False))

        mb_pair = sha_to_main_build.get(sha)
        train_id = mb_pair[0] if mb_pair is not None else sha_to_train.get(sha) or model_to_train.get(model_id.upper())
        if train_id not in trains:
            train_id = None
        train_obj = trains.get(train_id) if train_id is not None else None
        main_obj = mb_pair[1] if mb_pair is not None else None

        analyzed_exec += 1
        if lang_str is not None and lang_str.startswith("mn10300") and gate_clean:
            mn_clean += 1

        caps = _capabilities_from_train_and_stage(
            sha=sha,
            stage_kind=stage_kind,
            base_va_hex=base_va_hex,
            train=train_obj,
            main_build=main_obj,
        )
        entries.append(
            cast(
                JsonValue,
                {
                    "program_id": _normalize_program_id(raw_prog, used_ids),
                    "unique_name": raw_prog.lstrip("/"),
                    "sha256": sha,
                    "model_id": model_id,
                    "firmware_train_id": train_id,
                    "stage_kind": stage_kind,
                    "language_id": lang_str,
                    "base_va_hex": base_va_hex,
                    "size_bytes": int(str(p.get("size_bytes", 0))),
                    "executable": True,
                    "instructions": int(str(p.get("instructions", 0))),
                    "functions": int(str(p.get("functions", 0))),
                    "decompiled_functions": int(str(p.get("decompiled_functions", 0))),
                    "undefined_code_bytes": int(str(p.get("undefined_code_bytes", 0))),
                    "mn_todo_in_functions": int(str(p.get("mn_todo_in_functions", 0))),
                    "bad_instruction_bookmarks": int(str(p.get("bad_instruction_bookmarks", 0))),
                    "gate_all_zero_undef": gate_clean,
                    "capabilities": caps,
                },
            )
        )

    for n in as_list(fleet.get("non_mn103_and_container_binaries", [])):
        if not isinstance(n, dict):
            continue
        sha = str(n.get("sha256", "")).strip().lower()
        if not sha or sha in seen_shas:
            continue
        seen_shas.add(sha)
        uname = str(n.get("unique_name", ""))
        model_id = str(n.get("model_id", "UNKNOWN"))
        stage_kind = str(n.get("stage_kind", "OTHER"))
        base_va_hex = str(n.get("base_va_hex") or "0x00000000")
        train_id = sha_to_train.get(sha) or model_to_train.get(model_id.upper())
        if train_id not in trains:
            train_id = None
        train_obj = trains.get(train_id) if train_id is not None else None
        non_exec += 1

        caps = _capabilities_from_train_and_stage(
            sha=sha,
            stage_kind=stage_kind,
            base_va_hex=base_va_hex,
            train=train_obj,
            main_build=None,
        )
        entries.append(
            cast(
                JsonValue,
                {
                    "program_id": _normalize_program_id(uname, used_ids),
                    "unique_name": uname,
                    "sha256": sha,
                    "model_id": model_id,
                    "firmware_train_id": train_id,
                    "stage_kind": stage_kind,
                    "language_id": None,
                    "base_va_hex": base_va_hex,
                    "size_bytes": int(str(n.get("size_bytes", 0))),
                    "executable": False,
                    "instructions": 0,
                    "functions": 0,
                    "decompiled_functions": 0,
                    "undefined_code_bytes": 0,
                    "mn_todo_in_functions": 0,
                    "bad_instruction_bookmarks": 0,
                    "gate_all_zero_undef": False,
                    "non_executable_reason": _infer_non_executable_reason(n),
                    "capabilities": caps,
                },
            )
        )

    payload: JsonDict = {
        "schema_version": "1.0.0",
        "total_catalog_binaries": len(entries),
        "analyzed_executable_programs": analyzed_exec,
        "mn103s_zero_undef_programs": mn_clean,
        "non_executable_or_container_count": non_exec,
        "entries": entries,
    }
    digest = hashlib.sha256(json.dumps(payload, sort_keys=True, ensure_ascii=False).encode("utf-8")).hexdigest()
    payload["bundle_sha256"] = digest
    return payload
