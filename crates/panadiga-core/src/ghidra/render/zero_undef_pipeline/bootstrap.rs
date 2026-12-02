//! Bootstrap, JSON SSOT loader, generic binary importer, and measurement helpers
//! for the generated `ghidra_zero_undef_pipeline.py` script.

pub(super) const PY_BOOTSTRAP: &str = r#"r"""Panadiga 4-pass zero-``??`` Ghidra recovery pipeline (CPython 3 + PyGhidra).

Operates ONLY on isolated/cloned Ghidra projects (default ``Panadiga_MN103S_ZeroUndef``)
and the patched Ghidra install dir configured via ``PANADIGA_GHIDRA_PATCHED``;
the original ``Panadiga_MN103S`` project and stock ``GhidraMn10300`` language are never touched.

Usage (from repo root)::

    python tools/ghidra/ghidra_zero_undef_pipeline.py <stage> [--only NAME]
    python tools/ghidra/ghidra_zero_undef_pipeline.py all --binary path/to/fw.bin --model DMR-EH55

Stages: ``import-loader``, ``baseline``, ``pass2``, ``pass3``, ``pass4``, ``verify``, ``all``.
"""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import re
import struct
import sys
import time

REPO = pathlib.Path(__file__).resolve().parents[2]
TOOLS = REPO / "tools" / "ghidra"
# tools/ghidra/java would shadow JPype's top-level `java` package until JPype boots.
sys.path[:] = [p for p in sys.path if os.path.normcase(os.path.abspath(p or os.getcwd())) != os.path.normcase(str(TOOLS))]

_GHIDRA_PATCHED_RAW = (os.environ.get("PANADIGA_GHIDRA_PATCHED") or os.environ.get("GHIDRA_INSTALL_DIR") or "").strip()
GHIDRA_PATCHED = pathlib.Path(_GHIDRA_PATCHED_RAW) if _GHIDRA_PATCHED_RAW else None
PROJECT_DIR = os.environ.get("PANADIGA_GHIDRA_PROJECT_DIR", str(REPO / "tmp" / "ghidra_projects"))
PROJECT_NAME = "Panadiga_MN103S_ZeroUndef"
SOURCE_PROJECT_NAME = "Panadiga_MN103S"
REPORT_DIR = pathlib.Path(os.environ.get("PANADIGA_ZERO_UNDEF_REPORTS", str(REPO / "docs" / "audits" / "zero_undef")))
WORK_DIR = pathlib.Path(os.environ.get("PANADIGA_ZERO_UNDEF_WORK", str(REPO / "tmp" / "zero_undef_work")))
SSOT_MAPS_PATH = TOOLS / "ghidra_ssot_maps.json"

LOADER_NAME = "eh55_loader_ver061_256k.bin"
LOADER_SRC = REPO / "firmware_and_images" / LOADER_NAME
LOADER_BASE = 0x44000000


def _load_ssot_maps(path: pathlib.Path = SSOT_MAPS_PATH, *, strict: bool = False) -> dict:
    if not path.is_file():
        if strict:
            raise SystemExit("Missing SSOT Ghidra maps manifest: %s (run `panadiga ghidra export-all --dir tools/ghidra`)" % path)
        return {}
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
        if not isinstance(data, dict) or not data.get("stages"):
            raise ValueError("SSOT Ghidra maps JSON missing required 'stages' key")
        return data
    except Exception as exc:
        if strict:
            raise SystemExit("Invalid SSOT Ghidra maps manifest %s: %s" % (path, exc))
        return {}


def _require_ssot_maps() -> dict:
    if _SSOT.get("stages"):
        return _SSOT
    return _load_ssot_maps(SSOT_MAPS_PATH, strict=True)


_SSOT = _load_ssot_maps()
LANGUAGE_ID = _SSOT.get("language_id", "mn10300:LE:32:default")
COMPILER_ID = _SSOT.get("compiler_id", "default")
DEFAULT_MODEL = _SSOT.get("default_model", "DMR-EH55")
MODEL_MEMORY_MAPS = _SSOT.get("model_memory_maps", {})
GENERIC_STAGE_RULES = _SSOT.get("generic_stage_rules", {})
STAGES = {
    s["key"]: (
        s["program_path"],
        (REPO / s["repo_relative_binary"]) if s.get("repo_relative_binary") else pathlib.Path(s.get("default_binary", s["key"])),
    )
    for s in _SSOT.get("stages", ())
}
STAGE_BASES = {s["key"]: int(s["base_va"], 0) for s in _SSOT.get("stages", ())}
STAGE_ENTRY_SEEDS = {s["key"]: tuple(int(v, 0) for v in s.get("entry_seeds", ())) for s in _SSOT.get("stages", ())}
SPOT_CHECK_OPCODES = {
    s["key"]: tuple(int(v, 0) for v in s["spot_check_opcodes"])
    for s in _SSOT.get("stages", ())
    if s.get("spot_check_opcodes")
}
MMIO_WINDOWS = tuple(
    (w["name"], int(w["start"], 0), int(w["end"], 0))
    for w in _SSOT.get("volatile_mmio_windows", ())
)
TAINTED_FUNCTIONS = tuple(int(v, 0) for v in _SSOT.get("tainted_functions", ()))

DECOMP_BAD_TOKENS = ("mn_todo", "halt_baddata", "Bad instruction", "BAD_INSTRUCTION")
PAD_BYTES = (0x00, 0xFF)
ERROR_BM = "Error"
AUTO_BM_TYPE = "Analysis"
AUTO_DATA_CAT = "Panadiga-AutoData"
RESIDUAL_CAT = "Panadiga-Residual"
TRAP4_CAT = "Trap4-MidInsnOverlap"
EXTERNAL_CAT = "Panadiga-ExternalFlow"
S_BOX_SIGNATURE = bytes.fromhex("0001bb9c3f5ec73e36a4929338")
CLI_ENTRY_SIZE = 20
MECHA_RECORD_SIZE = 0x34
MAX_ARRAY_CHUNK = 0x10000
MIN_PTR_RUN = 6
MIN_PAD_RUN = 16
MAX_TINY_PAD = 31
LARGE_IMAGE_BYTES = 2 * 1024 * 1024

ALLOWED_TEXT_BYTES = frozenset(b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789 _-[]/:.,()%!+=*?<>'\"\t\r\n")
KNOWN_TEXT_PREFIXES = (b"[nfrom]", b"[RTSC]", b"[DAVIS]", b"[SDDIAG]", b"[SDCD]", b"src/")
STRONG_PROLOGUE_RE = re.compile(rb"\xCF[\x00-\xFF]\x3F?\xF8\xFE[\x80-\xFF]", re.S)
STRING_RE = re.compile(rb"(?<![\x20-\x7e\t\r\n])[\x20-\x7e\t\r\n]{5,}\x00")
SJIS_RE = re.compile(rb"(?<![\x20-\x7e\x81-\x9f\xe0-\xfc])(?:[\x20-\x7e]|[\x81-\x9f\xe0-\xfc][\x40-\x7e\x80-\xfc]){3,}\x00")
NONEXIST_ADDR_RE = re.compile(r"memory at ([0-9a-fA-F]+)")
FLOW_FROM_RE = re.compile(r"flow from ([0-9a-fA-F]+)")


def start_ghidra():
    if GHIDRA_PATCHED is None or not GHIDRA_PATCHED.is_dir():
        raise SystemExit(
            "PANADIGA_GHIDRA_PATCHED (or GHIDRA_INSTALL_DIR) must point to a valid patched Ghidra directory"
        )
    import pyghidra

    pyghidra.start(install_dir=GHIDRA_PATCHED)
    import java.lang  # noqa: F401
    sys.path.append(str(TOOLS))
    return pyghidra


def guard_project(project_name: str = PROJECT_NAME) -> None:
    if project_name.strip().lower() == SOURCE_PROJECT_NAME.lower():
        raise SystemExit("refusing to operate on the read-only source project %s" % SOURCE_PROJECT_NAME)


def to_u32(value: int) -> int:
    return value & 0xFFFFFFFF


def va_addr(prog, va: int):
    return prog.getAddressFactory().getDefaultAddressSpace().getAddress(va)


class tx:
    """Context manager for a Ghidra program transaction."""

    def __init__(self, prog, message: str):
        self.prog = prog
        self.message = message
        self.id = None

    def __enter__(self):
        self.id = self.prog.startTransaction(self.message)
        return self.prog

    def __exit__(self, exc_type, exc, tb):
        self.prog.endTransaction(self.id, exc_type is None)
        return False
"#;
