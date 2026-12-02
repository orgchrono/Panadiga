"""Deterministic fleet MAIN build metadata harvester for `profiles/firmware_trains/*.json`."""

from __future__ import annotations

from collections.abc import Mapping
import json
import re
import subprocess
import tempfile
from pathlib import Path
from types import MappingProxyType
from typing import Final

from scripts.panadiga_cli_bridge import JsonDict, JsonValue, resolve_panadiga_cli_prefix
from scripts.panadiga_ops import build_env
from scripts.reveng._discovery_common import build_common_discovery_parser, emit_report, save_json_dict

DEFAULT_GHIDRA_MAPS_PATH: Final[Path] = Path("profiles/forensic_atlas/ghidra_binary_maps.json")
DEFAULT_FLEET_CATALOG_PATH: Final[Path] = Path(
    r"C:\ghidra\staging\decrypted_fleet\fleet_decrypted_catalog.json"
)
DEFAULT_PLAINTEXT_DIR: Final[Path] = Path(r"C:\ghidra\staging\decrypted_fleet\unique_plaintext")

# Unique 21-byte MN103S pre_update_firm <deviceinfo> model + OEM guard opcode sequence:
#   cmp 0, d0 (a0 00); beq +5 (c8 05); mov ..., d0; movbu (...), d0; cmp -1, d0; beq +5 (c8 05); ...
_FMU_DEVINFO_RE: Final[re.Pattern[bytes]] = re.compile(
    rb"\xa0\x00\xc8\x05\xcc.{9,11}\xf1.\xc8\x05\xcc..",
    re.DOTALL,
)

# Verified train-level BGO geometries (empirical PROG/MAIN tables + profiles/nor_layouts/*.json)
_TRAIN_NATIVE_BGO_GEOMETRY: Final[Mapping[str, tuple[str, str]]] = MappingProxyType(
    {
        "eh50_ecb64_frm": ("BGO_35SEC_4MB_0X84200000", "0x8420_0000"),
        "loader_ver018_xip_main52df6": ("BGO_15SEC_8MB_0X84700000", "0x8470_0000"),
        "loader_ver027_toc48_main57": ("BGO_45SEC_8MB_0X84130000", "0x8413_0000"),
        "loader_ver061_toc48_main57": ("BGO_45SEC_8MB_0X84130000", "0x8413_0000"),
        "loader_ver063_bootbin": ("BGO_35SEC_4MB_0X84200000", "0x8420_0000"),
        "prog061_mini_4mb_main57": ("BGO_35SEC_4MB_0X84200000", "0x8420_0000"),
        "prog071_toc64_main50622": ("BGO_35SEC_4MB_0X84200000", "0x8420_0000"),
        "prog201_4mb_main50622": ("BGO_35SEC_4MB_0X84200000", "0x8420_0000"),
        "prog201_8mb_main50622_ez49v": ("BGO_21SEC_8MB_0X84720000", "0x8472_0000"),
        "prog202_8mb_main50622_ez49v": ("BGO_21SEC_8MB_0X84720000", "0x8472_0000"),
        "prog205_4mb_main50622": ("BGO_35SEC_4MB_0X84200000", "0x8420_0000"),
        "toc48_main57_ex80": ("BGO_35SEC_4MB_0X84200000", "0x8420_0000"),
        "toc64_main57_ex81": ("BGO_35SEC_4MB_0X84200000", "0x8420_0000"),
    }
)


def format_ssot_u32_hex(value: int) -> str:
    """Format a 32-bit unsigned integer into canonical `0xXXXX_XXXX` SSOT hex."""
    return f"0x{(value >> 16) & 0xFFFF:04X}_{value & 0xFFFF:04X}"


def detect_unique_fmu_devinfo_site(
    raw: bytes,
    base_va: int,
    build_id: str,
) -> JsonDict | None:
    """Locate a unique 21-byte MN103S `<deviceinfo>` model/OEM branch guard in an unpacked `MAIN`."""
    matches = [m for m in _FMU_DEVINFO_RE.finditer(raw) if len(m.group(0)) == 21]
    if len(matches) != 1:
        return None
    m = matches[0]
    expect = bytes(m.group(0))
    if expect[2:4] != b"\xc8\x05" or expect[16:18] != b"\xc8\x05":
        return None
    replaced = bytearray(expect)
    replaced[2] = 0xCA
    replaced[16] = 0xCA
    va = base_va + m.start()
    slug = re.sub(r"[^a-z0-9]+", "_", build_id.lower()).strip("_")
    return {
        "name": f"fmu_devinfo_{slug}",
        "description": f"{build_id} pre_update_firm <deviceinfo> model + oem beq +5 -> bra +5",
        "va": f"0x{va:08X}",
        "expect_hex": expect.hex(),
        "replace_hex": bytes(replaced).hex(),
    }


def _derive_slot_and_build_id(stage_key: str, model_id: str) -> tuple[str, str]:
    key_clean = stage_key.strip()
    upper = key_clean.upper()
    if upper.startswith("MAIN") and upper != "MAIN" and "." not in upper and len(upper) <= 10:
        return upper, upper.removeprefix("MAIN")
    prefix = re.sub(r"^DMR-", "", model_id.strip().upper())
    prefix = re.sub(r"[^A-Z0-9]", "", prefix)
    build_id = f"{prefix}_MAIN" if prefix else "MAIN"
    return "MAIN", build_id


def _infer_tv_standard(source_meta: JsonDict) -> str:
    region = source_meta.get("region")
    if isinstance(region, dict):
        tv = str(region.get("tvStandard") or "").strip().lower()
        if "ntsc" in tv and "pal-m" in tv:
            return "ntsc-m"
        if "ntsc" in tv:
            return "ntsc-m"
        if "secam" in tv and "pal" in tv:
            return "pal"
        if "pal" in tv:
            return "pal"
    return "pal"


def _as_int(val: JsonValue, default: int = 0) -> int:
    if isinstance(val, int) and not isinstance(val, bool):
        return val
    if isinstance(val, str):
        try:
            return int(val, 0)
        except ValueError:
            return default
    return default


def _extract_frm_main_version(frm_path: Path, expected_slot: str) -> str:
    if not frm_path.is_file():
        return "0x0000"
    cmd_prefix = resolve_panadiga_cli_prefix()
    with tempfile.TemporaryDirectory(prefix="panadiga_toc_ver_") as td:
        out_json = Path(td) / "toc.json"
        res = subprocess.run(
            [*cmd_prefix, "frm", "dump-toc", str(frm_path), "--json", str(out_json)],
            capture_output=True,
            text=True,
            env=build_env(),
            check=False,
        )
        if res.returncode != 0 or not out_json.is_file():
            return "0x0000"
        doc = json.loads(out_json.read_text(encoding="utf-8"))
        entries = doc.get("decrypted_toc", [])
        if not isinstance(entries, list):
            return "0x0000"
        target = expected_slot.strip().upper()
        fallback_ver: str | None = None
        for item in entries:
            if not isinstance(item, dict):
                continue
            name = str(item.get("module_name") or "").strip().upper()
            ver_hex = str(item.get("version_u16_hex") or "").strip()
            if not ver_hex.startswith("0x"):
                continue
            formatted = f"0x{int(ver_hex, 16):04X}"
            if name == target:
                return formatted
            if fallback_ver is None and name.startswith("MAIN"):
                fallback_ver = formatted
        if fallback_ver is not None:
            return fallback_ver
    return "0x0000"


def _nor_geometry_for_train(train_id: str, profiles_dir: Path) -> tuple[str, str]:
    nor_dir = profiles_dir / "nor_layouts"
    if nor_dir.is_dir():
        for path in sorted(nor_dir.glob("*.json")):
            layout = json.loads(path.read_text(encoding="utf-8"))
            if layout.get("train_ref") != train_id:
                continue
            flash_ref = str(layout.get("flash_ref") or "")
            flash_mb = 8 if "8mb" in flash_ref.lower() or "064" in flash_ref else 4
            for reg in layout.get("regions", []):
                if isinstance(reg, dict) and reg.get("kind") == "bgo":
                    start_off = int(str(reg.get("start_offset", "0x0")).replace("_", ""), 16)
                    end_off = int(str(reg.get("end_offset", "0x0")).replace("_", ""), 16)
                    sectors = ((end_off + 1) - start_off) // 0x1_0000
                    flash_va = 0x8400_0000 | start_off
                    return (
                        f"BGO_{sectors}SEC_{flash_mb}MB_0X{flash_va:08X}",
                        format_ssot_u32_hex(flash_va),
                    )
    return _TRAIN_NATIVE_BGO_GEOMETRY.get(train_id, ("BGO_35SEC_4MB_0X84200000", "0x8420_0000"))


def harvest_fleet_main_builds(
    *,
    profiles_dir: Path,
    ghidra_maps_path: Path = DEFAULT_GHIDRA_MAPS_PATH,
    catalog_path: Path = DEFAULT_FLEET_CATALOG_PATH,
    plaintext_dir: Path = DEFAULT_PLAINTEXT_DIR,
    apply: bool = False,
    extract_frm_versions: bool = True,
) -> JsonDict:
    """Populate missing MN103S `main_builds` across `profiles/firmware_trains/*.json` from verified artifacts."""
    maps_doc = json.loads(ghidra_maps_path.read_text(encoding="utf-8"))
    cat_doc = json.loads(catalog_path.read_text(encoding="utf-8"))

    ub_by_sha: dict[str, JsonDict] = {
        str(u.get("sha256") or "").lower(): u
        for u in cat_doc.get("unique_binaries", [])
        if isinstance(u, dict) and u.get("sha256")
    }
    source_by_sha: dict[str, JsonDict] = {}
    for src in cat_doc.get("sources", []):
        if not isinstance(src, dict):
            continue
        for st in src.get("stages", []):
            if isinstance(st, dict) and st.get("stage_kind") == "MAIN" and st.get("sha256"):
                source_by_sha.setdefault(str(st["sha256"]).lower(), src)

    trains_dir = profiles_dir / "firmware_trains"
    trains_by_id: dict[str, tuple[Path, JsonDict]] = {}
    for path in sorted(trains_dir.glob("*.json")):
        obj = json.loads(path.read_text(encoding="utf-8"))
        if isinstance(obj.get("id"), str):
            trains_by_id[obj["id"]] = (path, obj)

    added: list[JsonValue] = []
    skipped: list[JsonValue] = []
    modified_trains: set[str] = set()

    for entry in maps_doc.get("entries", []):
        if not isinstance(entry, dict):
            continue
        if entry.get("stage_kind") != "MAIN" or not str(entry.get("language_id") or "").startswith("mn10300"):
            continue
        train_id = str(entry.get("firmware_train_id") or "")
        if train_id not in trains_by_id:
            continue
        sha = str(entry.get("sha256") or "").lower()
        base_va_hex = str(entry.get("base_va_hex") or "0x0")
        base_va = int(base_va_hex, 16)
        size_bytes = _as_int(entry.get("size_bytes"))
        prog_id = str(entry.get("program_id") or "")

        ub = ub_by_sha.get(sha, {})
        src = source_by_sha.get(sha, {})
        model_id = str(ub.get("model_id") or src.get("resolved_model_id") or "")
        stage_key = str(ub.get("stage_key") or "")
        slot_name, build_id = _derive_slot_and_build_id(stage_key, model_id)

        _tpath, train_obj = trains_by_id[train_id]
        raw_builds = train_obj.get("main_builds")
        builds: list[JsonValue] = [b for b in raw_builds if isinstance(b, dict)] if isinstance(raw_builds, list) else []

        existing_shas = {
            str(b.get(k) or "").lower()
            for b in builds
            if isinstance(b, dict)
            for k in ("unpacked_sha256", "patched_unpacked_sha256")
            if b.get(k)
        }
        existing_ids = {str(b.get("build_id") or "").upper() for b in builds if isinstance(b, dict)}
        existing_sizes = {_as_int(b.get("unpacked_size")) for b in builds if isinstance(b, dict)}
        if sha in existing_shas or build_id.upper() in existing_ids or size_bytes in existing_sizes:
            skipped.append({"program_id": prog_id, "train_id": train_id, "reason": "already_covered", "build_id": build_id})
            continue

        origin = str(src.get("origin") or "")
        frm_ver = (
            _extract_frm_main_version(Path(origin), slot_name)
            if extract_frm_versions and origin and "!" not in origin and origin.upper().endswith(".FRM")
            else "0x0000"
        )
        geom_id, flash_base_ssot = _nor_geometry_for_train(train_id, profiles_dir)

        bin_path = plaintext_dir / f"{prog_id}.bin"
        fmu_site: JsonDict | None = None
        if bin_path.is_file():
            fmu_site = detect_unique_fmu_devinfo_site(bin_path.read_bytes(), base_va, build_id)

        markers: list[JsonValue] = [model_id] if model_id else []
        new_build: JsonDict = {
            "build_id": build_id,
            "slot_name": slot_name,
            "frm_version_u16": frm_ver,
            "base_va": format_ssot_u32_hex(base_va),
            "unpacked_size": size_bytes,
            "region_tv_standard": _infer_tv_standard(src),
            "model_markers": markers,
            "native_bgo_geometry_id": geom_id,
            "native_bgo_flash_base_va": flash_base_ssot,
            **({"fmu_devinfo_site": fmu_site} if fmu_site is not None else {}),
            "unpacked_sha256": sha,
        }
        builds.append(new_build)
        train_obj["main_builds"] = builds
        modified_trains.add(train_id)
        added.append(
            {
                "program_id": prog_id,
                "train_id": train_id,
                "build_id": build_id,
                "slot_name": slot_name,
                "frm_version_u16": frm_ver,
                "native_bgo_geometry_id": geom_id,
                "has_fmu_devinfo_site": fmu_site is not None,
            }
        )

    if apply:
        for tid in sorted(modified_trains):
            path, obj = trains_by_id[tid]
            save_json_dict(path, obj)

    modified_list: list[JsonValue] = [*sorted(modified_trains)]
    return {
        "apply": apply,
        "added_count": len(added),
        "skipped_count": len(skipped),
        "modified_trains": modified_list,
        "added": added,
        "skipped": skipped,
    }


def main(argv: list[str] | None = None) -> int:
    """CLI entrypoint for `fleet_main_builds.py`."""
    parser = build_common_discovery_parser("Harvest verified MN103S MAIN build specs into profiles/firmware_trains/")
    parser.add_argument("--ghidra-maps", type=Path, default=DEFAULT_GHIDRA_MAPS_PATH)
    parser.add_argument("--catalog", type=Path, default=DEFAULT_FLEET_CATALOG_PATH)
    parser.add_argument("--plaintext-dir", type=Path, default=DEFAULT_PLAINTEXT_DIR)
    parser.add_argument("--no-frm-versions", action="store_true")
    args = parser.parse_args(argv)
    rep = harvest_fleet_main_builds(
        profiles_dir=args.profiles_dir,
        ghidra_maps_path=args.ghidra_maps,
        catalog_path=args.catalog,
        plaintext_dir=args.plaintext_dir,
        apply=bool(args.apply),
        extract_frm_versions=not bool(args.no_frm_versions),
    )
    emit_report(rep, args.json)
    modified_raw = rep["modified_trains"]
    modified_count = len(modified_raw) if isinstance(modified_raw, list) else 0
    if args.json is None or str(args.json) != "-":
        print(
            f"[fleet_main_builds] added={rep['added_count']} skipped={rep['skipped_count']} "
            f"trains={modified_count} apply={rep['apply']}"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
