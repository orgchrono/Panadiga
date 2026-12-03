"""Regression tests for --clean-pico validation plumbing and workflow supply-chain guards."""

from __future__ import annotations

import os
from collections.abc import Mapping
from pathlib import Path

import pytest

from scripts import validate, validate_gates
from scripts.build_lanes import pico as pico_lane
from scripts.panadiga_ops import ROOT


def test_validate_cli_threads_clean_pico_flag(monkeypatch: pytest.MonkeyPatch) -> None:
    """Verify --clean-pico defaults to False and forwards True into sequential and parallel runners."""
    assert validate.parse_args([]).clean_pico is False
    assert validate.parse_args(["--clean-pico"]).clean_pico is True

    calls: list[tuple[str, bool]] = []

    def _fake_seq(_env: Mapping[str, str], *, ghidra_smoke: bool = False, clean_pico: bool = False) -> None:
        _ = ghidra_smoke
        calls.append(("seq", clean_pico))

    def _fake_par(
        _env: Mapping[str, str],
        _max_jobs: int,
        *,
        ghidra_smoke: bool = False,
        clean_pico: bool = False,
    ) -> None:
        _ = ghidra_smoke
        calls.append(("par", clean_pico))

    monkeypatch.setattr(validate, "run_sequential_gates", _fake_seq)
    monkeypatch.setattr(validate, "run_parallel_lanes", _fake_par)
    monkeypatch.setattr(validate, "ensure_disk_headroom", lambda _root: None)

    assert validate.main(["--sequential", "--clean-pico"]) == 0
    assert validate.main(["--clean-pico"]) == 0
    assert calls == [("seq", True), ("par", True)]


def test_run_sequential_gates_forwards_clean_pico_without_breaking_legacy_mocks(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Verify legacy 2-arg mocks work when clean_pico=False and True forwards to _gate_c11_host."""
    for attr in ("_gate_rust", "_gate_typescript", "_gate_vitest", "_gate_jscpd", "_gate_uxlint", "_gate_playwright", "_gate_ghidra", "_gate_python"):
        monkeypatch.setattr(validate_gates, attr, lambda _e, *, capture_output=False: None)

    monkeypatch.setattr(validate_gates, "_gate_c11_host", lambda _e, *, capture_output=False: None)
    validate_gates.run_sequential_gates({}, clean_pico=False)

    received: list[bool] = []

    def _c11_spy(_e: Mapping[str, str], *, capture_output: bool = False, clean_pico: bool = False) -> None:
        _ = capture_output
        received.append(clean_pico)

    monkeypatch.setattr(validate_gates, "_gate_c11_host", _c11_spy)
    validate_gates.run_sequential_gates({}, clean_pico=True)
    assert received == [True]


def test_build_single_pico_board_clean_wipes_stale_dir(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Confirm clean=True deletes pre-existing CMake cache directory before compiling."""
    fw_dir = tmp_path / "fw"
    fw_dir.mkdir()
    build_root = tmp_path / "pico-build"
    stale_marker = build_root / "pico" / "CMakeCache.txt"
    stale_marker.parent.mkdir(parents=True)
    stale_marker.write_text("stale", encoding="utf-8")

    def _fake_run_step(cmd: list[str], **_kwargs: object) -> str:
        if cmd[1] == "-S":
            assert not stale_marker.exists()
            (build_root / "pico").mkdir(parents=True, exist_ok=True)
        elif cmd[1] == "--build":
            (build_root / "pico" / "picofw.uf2").write_bytes(b"UF2\n")
        return ""

    monkeypatch.setattr(pico_lane, "run_step", _fake_run_step)
    board, uf2_path, _ = pico_lane._build_single_pico_board("pico", fw_dir, build_root, {}, clean=True)
    assert board == "pico"
    assert uf2_path.is_file()


def test_build_pico_nocache_sets_clean_flag(monkeypatch: pytest.MonkeyPatch) -> None:
    """Confirm build_pico(use_cache=False) requests clean board rebuilds."""
    seen_clean: list[bool] = []

    monkeypatch.setattr(pico_lane, "prepare_pico_env", lambda _e, **_kw: {})
    monkeypatch.setattr(pico_lane, "pico_digest_and_outputs", lambda _r, _e: ("abc", []))
    monkeypatch.setattr(pico_lane, "is_step_fresh", lambda *_args: True)

    def _fake_compile(_env: Mapping[str, str], *, clean: bool = False) -> tuple[Path, Path]:
        seen_clean.append(clean)
        return Path("rp2040.uf2"), Path("rp2350.uf2")

    monkeypatch.setattr(pico_lane, "compile_pico_boards_parallel", _fake_compile)
    monkeypatch.setattr(pico_lane, "merge_and_sync_pico_uf2", lambda *_args, **_kwargs: None)

    assert pico_lane.build_pico({}, use_cache=False) is False
    assert seen_clean == [True]

    dag_text = (ROOT / "scripts" / "build_lanes" / "dag.py").read_text(encoding="utf-8")
    assert "compile_pico_boards_parallel(pico_env, clean=not selection.use_cache)" in dag_text


def test_ci_and_release_workflows_enforce_guards() -> None:
    """Verify CI checksum path consistency and release workflow supply-chain + gate parity."""
    ci_text = (ROOT / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
    assert '(cd release-apk && shasum -a 256 "panadiga-android-arm64.apk" > "panadiga-android-arm64.apk.sha256")' in ci_text
    assert "-r scripts/requirements-ci.txt" in ci_text
    assert "pip install --prefer-binary mypy pytest matplotlib" not in ci_text
    assert "npx --yes @tauri-apps/cli" not in ci_text
    assert "npm exec --no -- tauri" in ci_text

    req_text = (ROOT / "scripts" / "requirements-ci.txt").read_text(encoding="utf-8")
    for pkg in ("mypy==", "pytest==", "matplotlib=="):
        assert pkg in req_text, f"scripts/requirements-ci.txt missing pinned {pkg}"

    rel_text = (ROOT / ".github" / "workflows" / "release.yml").read_text(encoding="utf-8")
    assert "pip install --prefer-binary mypy pytest matplotlib" not in rel_text
    assert "npx --yes @tauri-apps/cli" not in rel_text
    for expected in (
        'INPUT_TAG_NAME: ${{ inputs.tag_name }}',
        '${{ inputs.tag_name }}',
        'INPUT_TAG_NAME:-}" == v*',
        'GITHUB_EVENT_NAME:-}" == "workflow_dispatch"',
        'startsWith(inputs.tag_name, \'v\')',
        "npm exec --no -- tauri",
        "cargo clippy -p panadiga-core -p panadiga-desktop --lib --target aarch64-linux-android --no-deps -- -D warnings",
        "npm run test:e2e",
        "-r scripts/requirements-ci.txt",
        "npm run uxlint",
        "npx --prefix apps/desktop jscpd --config .jscpd.json",
        "cargo fmt --all -- --check",
        "_gate_ghidra(env); _gate_c11_host(env)",
        "security-supply-chain:",
        "cargo deny check",
        "cargo audit",
        "gitleaks detect --source . --no-git --redact",
        "needs: [quality-gates, security-supply-chain, pico-firmware, build-release, release-android-apk]",
    ):
        assert expected in rel_text, f"release.yml missing required guard: {expected!r}"


def test_nocache_propagates_to_build_env_and_pico_lane() -> None:
    """Verify use_cache=False clears inherited compiler/npm cache overrides."""
    from scripts.build_cache.inventory import optimize_build_env

    dirty_env = {
        "PATH": os.environ.get("PATH", ""),
        "RUSTC_WRAPPER": "sccache",
        "PANADIGA_CCACHE": "ccache",
        "CCACHE_COMPILERCHECK": "content",
        "CMAKE_C_COMPILER_LAUNCHER": "ccache",
        "CMAKE_CXX_COMPILER_LAUNCHER": "ccache",
        "npm_config_prefer_offline": "true",
    }
    cleaned, active = optimize_build_env(dirty_env, root=ROOT, use_cache=False)
    assert active["step_cache"] == "disabled"
    for var_name in (
        "RUSTC_WRAPPER",
        "PANADIGA_CCACHE",
        "CCACHE_COMPILERCHECK",
        "CMAKE_C_COMPILER_LAUNCHER",
        "CMAKE_CXX_COMPILER_LAUNCHER",
        "npm_config_prefer_offline",
    ):
        assert var_name not in cleaned

    dag_text = (ROOT / "scripts" / "build_lanes" / "dag.py").read_text(encoding="utf-8")
    assert "prepare_pico_env(env, use_cache=selection.use_cache)" in dag_text
    assert "launch_gui(env, rebuild=False, use_cache=selection.use_cache)" in dag_text
