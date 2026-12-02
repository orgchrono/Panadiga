"""Panadiga universal 9 Quality Gates validation suite (Windows, Linux, macOS)."""

from __future__ import annotations

import os
import sys

_SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
sys.path = [os.path.dirname(_SCRIPT_DIR), *(p for p in sys.path if os.path.abspath(p or ".") != _SCRIPT_DIR)]

import argparse
import subprocess
import tempfile
import time
from typing import Mapping

from scripts.build_cache.disk_guard import ensure_disk_headroom
from scripts.build_cache.inventory import optimize_build_env
from scripts.panadiga_ops import ROOT, build_env, print_banner, print_status
from scripts.validate_gates import (
    C11_HOST_SOURCES,
    DESKTOP_DIR,
    PYTHON_COMPILE_TARGETS,
    run_parallel_lanes,
    run_sequential_gates,
)

__all__ = [
    "C11_HOST_SOURCES",
    "DESKTOP_DIR",
    "PYTHON_COMPILE_TARGETS",
    "main",
    "parse_args",
    "run_validation",
]


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Panadiga 9 Quality Gates runner.")
    parser.add_argument(
        "--sequential",
        action="store_true",
        help="Run all 9 quality gates sequentially with live unbuffered logs.",
    )
    parser.add_argument(
        "--jobs",
        type=int,
        default=max(2, min(9, os.cpu_count() or 4)),
        help="Maximum parallel validation lanes (default: min(9, cpu_count)).",
    )
    parser.add_argument(
        "--ghidra-smoke",
        action="store_true",
        help="Opt-in real PyGhidra + TrapAudit check against synthetic MN103S fixture (requires PANADIGA_GHIDRA_PATCHED).",
    )
    parser.add_argument(
        "--isolated-target",
        action="store_true",
        help="Isolate CARGO_TARGET_DIR inside OS temp directory to avoid Windows executable lock contention.",
    )
    parser.add_argument(
        "--clean-pico",
        action="store_true",
        help="Remove cached target/pico-build/{pico,pico2} directories before compiling Gate 8 ARM targets.",
    )
    return parser.parse_args(argv)


def run_validation(
    env: Mapping[str, str],
    *,
    sequential: bool = False,
    max_jobs: int | None = None,
    ghidra_smoke: bool = False,
    clean_pico: bool = False,
) -> float:
    """Execute all 9 Quality Gates (plus optional Ghidra smoke gate) and return total elapsed seconds."""
    start = time.monotonic()
    ensure_disk_headroom(ROOT)
    jobs = max_jobs if max_jobs is not None else max(2, min(9, os.cpu_count() or 4))
    if sequential:
        run_sequential_gates(env, ghidra_smoke=ghidra_smoke, clean_pico=clean_pico)
    else:
        run_parallel_lanes(env, jobs, ghidra_smoke=ghidra_smoke, clean_pico=clean_pico)

    elapsed = time.monotonic() - start
    suffix = " (+ Ghidra Smoke)" if ghidra_smoke else ""
    print_banner(
        f"ALL 9 COMMIT QUALITY GATES{suffix} PASSED! (Elapsed: {elapsed:.1f}s)\n"
        "Repository is in pristine condition for git commit & push.",
        ansi_color="32",
    )
    return elapsed


def main(argv: list[str] | None = None) -> int:
    """Execute all 9 mandatory Quality Gates (parallel DAG by default)."""
    args = parse_args(argv)
    base_env, _ = optimize_build_env(build_env(), root=ROOT, use_cache=True)
    env: Mapping[str, str] = (
        {**base_env, "CARGO_TARGET_DIR": os.path.join(tempfile.gettempdir(), "panadiga-validate-target")}
        if args.isolated_target
        else base_env
    )
    try:
        run_validation(
            env,
            sequential=args.sequential,
            max_jobs=args.jobs,
            ghidra_smoke=bool(args.ghidra_smoke),
            clean_pico=bool(args.clean_pico),
        )
    except (subprocess.CalledProcessError, RuntimeError, FileNotFoundError) as exc:
        print_status("FAIL", f"Validation gate failed: {exc}", "31")
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
