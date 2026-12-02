"""Best-effort, idempotent toolchain bootstrap shared by `build.cmd` and `build.sh`.

Guarantees (by construction):
  * never raises: every failure becomes a `[BOOTSTRAP] WARN` line and the build continues
    (lanes whose toolchain is absent already skip or report on their own);
  * idempotent: present tools are detected in milliseconds and nothing is downloaded;
  * opt-out: set `PANADIGA_NO_BOOTSTRAP=1` to disable all network/package installs.
"""

from __future__ import annotations

import importlib.util
import os
import platform
import shutil
import sys
import tempfile
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Final, Mapping, Protocol, Sequence

from scripts.bootstrap_host_env import (
    _install_via_os_pkg,
    _probe_ok,
    _run_quiet,
    _say,
    augment_host_paths as augment_host_paths,
    prepend_path_dir as prepend_path_dir,
)
from scripts.build_cache.disk_guard import ensure_disk_headroom

INFO_ONLY_FLAGS: Final[frozenset[str]] = frozenset(
    {"-h", "--help", "--cache-status", "--clean-cache", "--clean-all-caches"}
)
_DOWNLOAD_TIMEOUT_S: Final[int] = 90
_DOWNLOAD_CHUNK_BYTES: Final[int] = 65_536
_MAX_DOWNLOAD_BYTES: Final[int] = 256 * 1024 * 1024


class _SelectionLike(Protocol):
    @property
    def ci(self) -> bool: ...
    @property
    def frontend(self) -> bool: ...
    @property
    def pico(self) -> bool: ...
    @property
    def desktop(self) -> bool: ...
    @property
    def android(self) -> bool: ...


def _download(url: str, dest: Path) -> bool:
    parsed = urllib.parse.urlparse(url)
    if parsed.scheme.lower() != "https" or not parsed.netloc:
        _say("WARN", f"url recusada (somente https:// permitido): {url}")
        return False
    total = 0
    try:
        with urllib.request.urlopen(url, timeout=_DOWNLOAD_TIMEOUT_S) as resp, dest.open("wb") as out:  # noqa: S310
            while True:
                chunk: bytes = resp.read(_DOWNLOAD_CHUNK_BYTES)
                if not chunk:
                    break
                total += len(chunk)
                if total > _MAX_DOWNLOAD_BYTES:
                    _say("WARN", f"download excedeu limite de {_MAX_DOWNLOAD_BYTES} bytes: {url}")
                    out.close()
                    dest.unlink(missing_ok=True)
                    return False
                out.write(chunk)
        if total <= 0:
            dest.unlink(missing_ok=True)
            return False
        return dest.stat().st_size == total
    except (OSError, ValueError) as exc:
        dest.unlink(missing_ok=True)
        _say("WARN", f"download falhou ({url}): {exc}")
        return False


def ensure_rust(*, need_lint_components: bool = False) -> bool:
    """Ensure a working `cargo` (and `rustfmt`/`clippy` when requested)."""
    augment_host_paths()
    cargo = shutil.which("cargo")
    if cargo is None or not _probe_ok([cargo, "--version"], timeout=60):
        rustup = shutil.which("rustup")
        if rustup is not None and _run_quiet([rustup, "default", "stable"]):
            cargo = shutil.which("cargo")
        elif not os.environ.get("PANADIGA_NO_BOOTSTRAP"):
            _say("INFO", "cargo nao encontrado; instalando Rust via rustup (perfil minimal)...")
            with tempfile.TemporaryDirectory(prefix="panadiga_rustup_") as tmp:
                if sys.platform == "win32":
                    arch = "aarch64" if platform.machine().lower() in ("arm64", "aarch64") else "x86_64"
                    installer = Path(tmp) / "rustup-init.exe"
                    if _download(f"https://win.rustup.rs/{arch}", installer):
                        _run_quiet([str(installer), "-y", "--profile", "minimal", "--default-toolchain", "stable"])
                else:
                    script = Path(tmp) / "rustup-init.sh"
                    if _download("https://sh.rustup.rs", script):
                        _run_quiet(["sh", str(script), "-y", "--profile", "minimal", "--default-toolchain", "stable"])
            augment_host_paths()
            cargo = shutil.which("cargo")

    if cargo is None or not _probe_ok([cargo, "--version"], timeout=60):
        _say("WARN", "cargo indisponivel; instale em https://rustup.rs")
        return False

    if need_lint_components and not os.environ.get("PANADIGA_NO_BOOTSTRAP"):
        rustup = shutil.which("rustup")
        if rustup is not None and (not _probe_ok([cargo, "fmt", "--version"]) or not _probe_ok([cargo, "clippy", "--version"])):
            _say("INFO", "instalando componentes rustfmt e clippy...")
            _run_quiet([rustup, "component", "add", "rustfmt", "clippy"])
    return True


def ensure_node() -> bool:
    """Ensure `node` and `npm` are available on PATH."""
    augment_host_paths()
    if shutil.which("node") is not None and (shutil.which("npm") is not None or shutil.which("npm.cmd") is not None):
        return True
    if os.environ.get("PANADIGA_NO_BOOTSTRAP"):
        _say("WARN", "node/npm ausentes e PANADIGA_NO_BOOTSTRAP definido; pulando instalacao.")
        return False
    _say("INFO", "node/npm nao encontrados; instalando Node.js LTS...")
    _install_via_os_pkg(
        winget_ids=("OpenJS.NodeJS.LTS",),
        brew_pkgs=("node",),
        apt_pkgs=("nodejs", "npm"),
        dnf_pkgs=("nodejs", "npm"),
        pacman_pkgs=("nodejs", "npm"),
        apk_pkgs=("nodejs", "npm"),
        zypper_pkgs=("nodejs", "npm"),
    )
    augment_host_paths()
    if shutil.which("node") is not None:
        _say("OK", "Node.js disponivel.")
        return True
    _say("WARN", "nao foi possivel instalar Node.js automaticamente; instale em https://nodejs.org")
    return False


def ensure_frontend_node_modules(root: Path, env: Mapping[str, str] | None = None) -> bool:
    """Ensure `apps/desktop/node_modules` and local bin shims are populated idempotently."""
    desktop_dir = root / "apps" / "desktop"
    nm = desktop_dir / "node_modules"
    ext = ".cmd" if sys.platform == "win32" else ""
    ready = (
        (nm / ".package-lock.json").is_file()
        and (nm / ".bin" / f"vite{ext}").is_file()
        and (nm / ".bin" / f"tsc{ext}").is_file()
        and (nm / ".bin" / f"oxlint{ext}").is_file()
        and (nm / "@orgchrono" / "oxlint-plugin" / "package.json").is_file()
    )
    if ready:
        return True
    if os.environ.get("PANADIGA_NO_BOOTSTRAP"):
        return False
    npm = shutil.which("npm", path=env.get("PATH") if env else None)
    if npm is None:
        return False
    _say("INFO", "instalando dependencias npm em apps/desktop...")
    if (desktop_dir / "package-lock.json").is_file() and _run_quiet([npm, "--prefix", str(desktop_dir), "ci", "--no-audit", "--no-fund"], cwd=root, env=env):
        return True
    return _run_quiet([npm, "--prefix", str(desktop_dir), "install", "--no-audit", "--no-fund"], cwd=root, env=env)


def ensure_python_ci_tools(root: Path) -> bool:
    """Ensure `mypy` and `pytest` are importable for Gate 9 (supports PEP 668 via local `.venv`)."""
    if importlib.util.find_spec("mypy") is not None and importlib.util.find_spec("pytest") is not None:
        return True
    if os.environ.get("PANADIGA_NO_BOOTSTRAP"):
        return False
    _say("INFO", "instalando mypy e pytest para Quality Gate Python...")
    if _run_quiet([sys.executable, "-m", "pip", "install", "--disable-pip-version-check", "--quiet", "mypy", "pytest"], cwd=root):
        return True
    if _run_quiet([sys.executable, "-m", "pip", "install", "--user", "--disable-pip-version-check", "--quiet", "mypy", "pytest"], cwd=root):
        return True
    venv_dir = root / ".venv"
    venv_py = venv_dir / ("Scripts/python.exe" if sys.platform == "win32" else "bin/python")
    if not venv_py.is_file():
        _run_quiet([sys.executable, "-m", "venv", str(venv_dir)], cwd=root)
    if venv_py.is_file():
        return _run_quiet([str(venv_py), "-m", "pip", "install", "--disable-pip-version-check", "--quiet", "mypy", "pytest"], cwd=root)
    return False


def ensure_playwright_chromium(root: Path, env: Mapping[str, str] | None = None) -> bool:
    """Ensure Playwright Chromium browser binary exists for Gate 6 E2E tests."""
    src_env = env or os.environ
    cache_candidates: list[Path] = []
    if src_env.get("PLAYWRIGHT_BROWSERS_PATH"):
        cache_candidates.append(Path(src_env["PLAYWRIGHT_BROWSERS_PATH"]))
    if sys.platform == "win32" and src_env.get("LOCALAPPDATA"):
        cache_candidates.append(Path(src_env["LOCALAPPDATA"]) / "ms-playwright")
    elif sys.platform == "darwin":
        cache_candidates.append(Path.home() / "Library" / "Caches" / "ms-playwright")
    else:
        cache_candidates.append(Path.home() / ".cache" / "ms-playwright")
    if any(p.is_dir() and any(p.glob("chromium*")) for p in cache_candidates):
        return True
    if os.environ.get("PANADIGA_NO_BOOTSTRAP"):
        return False
    npx = shutil.which("npx", path=src_env.get("PATH"))
    if npx is None:
        return False
    _say("INFO", "instalando Chromium do Playwright para testes E2E...")
    return _run_quiet([npx, "--prefix", str(root / "apps" / "desktop"), "playwright", "install", "chromium"], cwd=root, env=src_env)


def ensure_pico_host_tools() -> None:
    """Best-effort install of `cmake` and `ninja` when `--pico` is explicitly requested."""
    augment_host_paths()
    need_cmake = shutil.which("cmake") is None
    need_ninja = shutil.which("ninja") is None
    if not (need_cmake or need_ninja) or os.environ.get("PANADIGA_NO_BOOTSTRAP"):
        return
    _say("INFO", "cmake/ninja ausentes; tentando instalar ferramentas CMake/Ninja...")
    _install_via_os_pkg(
        winget_ids=("Kitware.CMake", "Ninja-build.Ninja"),
        brew_pkgs=("cmake", "ninja"),
        apt_pkgs=("cmake", "ninja-build"),
        dnf_pkgs=("cmake", "ninja-build"),
        pacman_pkgs=("cmake", "ninja"),
        apk_pkgs=("cmake", "ninja"),
        zypper_pkgs=("cmake", "ninja"),
    )
    augment_host_paths()


def needs_bootstrap(argv: Sequence[str]) -> bool:
    """False for purely informational invocations and non-TTY zero-arg `--help` fallback."""
    items = list(argv)
    if not items:
        return sys.stdin.isatty() and sys.stdout.isatty()
    return not any(flag in INFO_ONLY_FLAGS for flag in items)


def ensure_dependencies(argv: Sequence[str], *, root: Path | None = None) -> None:
    """Resolve core toolchains early for CLI build invocations. Never raises."""
    try:
        augment_host_paths()
        if not needs_bootstrap(argv):
            return
        repo_root = root or Path(__file__).resolve().parent.parent
        ensure_disk_headroom(repo_root, keep_android=any(f in argv for f in ("--android", "--all")))
        need_ci = "--ci" in argv
        ensure_rust(need_lint_components=need_ci)
        if any(f in argv for f in ("--frontend", "--desktop", "--android", "--all", "--ci", "--tui")) or not any(
            f in argv for f in ("--pico", "--cli", "--run", "--rebuild-run")
        ):
            if ensure_node():
                ensure_frontend_node_modules(repo_root)
        if need_ci:
            ensure_python_ci_tools(repo_root)
            ensure_playwright_chromium(repo_root)
        if "--pico" in argv:
            ensure_pico_host_tools()
    except Exception as exc:  # noqa: BLE001 - bootstrap must never abort a build
        _say("WARN", f"bootstrap interrompido ({type(exc).__name__}): {exc}")


def ensure_selection_dependencies(selection: _SelectionLike, root: Path, env: dict[str, str]) -> None:
    """Ensure dependencies required by a chosen `PipelineSelection` (including TUI selections)."""
    try:
        augment_host_paths(env)
        ensure_disk_headroom(root, keep_android=selection.android)
        ensure_rust(need_lint_components=selection.ci)
        if selection.frontend or selection.desktop or selection.android or selection.ci:
            if ensure_node():
                augment_host_paths(env)
                ensure_frontend_node_modules(root, env)
        if selection.ci:
            ensure_python_ci_tools(root)
            ensure_playwright_chromium(root, env)
        if selection.pico:
            ensure_pico_host_tools()
            augment_host_paths(env)
    except Exception as exc:  # noqa: BLE001 - bootstrap must never abort a build
        _say("WARN", f"bootstrap de selecao interrompido ({type(exc).__name__}): {exc}")
