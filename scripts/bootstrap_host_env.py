"""Cross-platform host PATH discovery and OS package install helpers for bootstrap."""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
from pathlib import Path
from typing import Final, Mapping, MutableMapping, Sequence

_INSTALL_TIMEOUT_S: Final[int] = 1800


def _say(level: str, message: str) -> None:
    print(f"[BOOTSTRAP] {level}: {message}", flush=True)


def _norm_path_entry(path_str: str) -> str:
    stripped = path_str.rstrip("\\/")
    return stripped.lower() if sys.platform == "win32" else stripped


def prepend_path_dir(directory: Path, env: MutableMapping[str, str] | None = None) -> None:
    """Prepend `directory` to PATH in `env` (or `os.environ`) without duplicating entries."""
    target: MutableMapping[str, str] = env if env is not None else os.environ
    text = str(directory)
    current = target.get("PATH", "")
    existing = current.split(os.pathsep) if current else []
    wanted = _norm_path_entry(text)
    if any(_norm_path_entry(item) == wanted for item in existing if item):
        return
    target["PATH"] = f"{text}{os.pathsep}{current}" if current else text


def _run_quiet(
    cmd: Sequence[str],
    *,
    cwd: Path | None = None,
    env: Mapping[str, str] | None = None,
    timeout: int = _INSTALL_TIMEOUT_S,
) -> bool:
    try:
        proc = subprocess.run(
            list(cmd),
            cwd=str(cwd) if cwd is not None else None,
            env=dict(env) if env is not None else None,
            stdin=subprocess.DEVNULL,
            check=False,
            timeout=timeout,
        )
        return proc.returncode == 0
    except (OSError, subprocess.SubprocessError) as exc:
        _say("WARN", f"comando falhou ({' '.join(cmd[:2])}...): {exc}")
        return False


def _probe_ok(cmd: Sequence[str], *, env: Mapping[str, str] | None = None, timeout: int = 15) -> bool:
    try:
        proc = subprocess.run(
            list(cmd),
            env=dict(env) if env is not None else None,
            stdin=subprocess.DEVNULL,
            capture_output=True,
            check=False,
            timeout=timeout,
        )
        return proc.returncode == 0
    except (OSError, subprocess.SubprocessError):
        return False


def _discover_java_home(env: Mapping[str, str]) -> Path | None:
    explicit = (env.get("JAVA_HOME") or "").strip()
    java_name = "java.exe" if sys.platform == "win32" else "java"
    if explicit and (Path(explicit) / "bin" / java_name).is_file():
        return Path(explicit)
    candidates: list[Path] = []
    if sys.platform == "win32":
        pf = Path(env.get("ProgramFiles", r"C:\Program Files"))
        candidates.extend([
            pf / "Android" / "Android Studio" / "jbr",
            *sorted(pf.glob("Microsoft/jdk-*/"), reverse=True),
            *sorted(pf.glob("Eclipse Adoptium/jdk-*/"), reverse=True),
            *sorted(pf.glob("Java/jdk*/"), reverse=True),
        ])
    elif sys.platform == "darwin":
        candidates.extend([
            Path("/Applications/Android Studio.app/Contents/jbr/Contents/Home"),
            *sorted(Path("/Library/Java/JavaVirtualMachines").glob("*/Contents/Home"), reverse=True),
        ])
    else:
        candidates.extend([
            Path.home() / "android-studio" / "jbr",
            Path("/opt/android-studio/jbr"),
            *sorted(Path("/usr/lib/jvm").glob("java-*"), reverse=True),
        ])
    for cand in candidates:
        if (cand / "bin" / java_name).is_file():
            return cand
    return None


def augment_host_paths(env: MutableMapping[str, str] | None = None) -> None:
    """Discover Cargo, Node, JDK/JBR, CMake, Ninja, and ARM GCC across standard OS paths."""
    target: MutableMapping[str, str] = env if env is not None else os.environ
    path_val = target.get("PATH", "")
    cargo_bin = Path.home() / ".cargo" / "bin"
    if cargo_bin.is_dir():
        prepend_path_dir(cargo_bin, target)

    if sys.platform == "win32":
        pf = Path(target.get("ProgramFiles", r"C:\Program Files"))
        pf86 = Path(target.get("ProgramFiles(x86)", r"C:\Program Files (x86)"))
        local_app = Path(target.get("LOCALAPPDATA", ""))
        for node_dir in (pf / "nodejs", local_app / "Programs" / "nodejs"):
            if (node_dir / "node.exe").is_file():
                prepend_path_dir(node_dir, target)
        if not shutil.which("arm-none-eabi-gcc", path=path_val):
            for arm_base in (pf86 / "Arm GNU Toolchain arm-none-eabi", pf / "Arm GNU Toolchain arm-none-eabi"):
                for bin_dir in sorted(arm_base.glob("*/bin"), reverse=True):
                    if (bin_dir / "arm-none-eabi-gcc.exe").is_file():
                        prepend_path_dir(bin_dir, target)
                        break
        for vs_base in (pf86 / "Microsoft Visual Studio", pf / "Microsoft Visual Studio"):
            for year in ("2022", "2019"):
                for sku in ("BuildTools", "Community", "Professional", "Enterprise"):
                    vs_cm = vs_base / year / sku / "Common7" / "IDE" / "CommonExtensions" / "Microsoft" / "CMake"
                    if (vs_cm / "CMake" / "bin" / "cmake.exe").is_file():
                        prepend_path_dir(vs_cm / "CMake" / "bin", target)
                    if (vs_cm / "Ninja" / "ninja.exe").is_file():
                        prepend_path_dir(vs_cm / "Ninja", target)
        if (pf / "CMake" / "bin" / "cmake.exe").is_file():
            prepend_path_dir(pf / "CMake" / "bin", target)
    else:
        for posix_dir in (
            Path("/opt/homebrew/bin"),
            Path("/usr/local/bin"),
            *sorted((Path.home() / ".nvm" / "versions" / "node").glob("*/bin"), reverse=True),
        ):
            if posix_dir.is_dir():
                prepend_path_dir(posix_dir, target)

    pico_sdk_tools = Path.home() / ".pico-sdk"
    if pico_sdk_tools.is_dir():
        for sub in ("cmake", "ninja", "toolchain"):
            for bin_dir in sorted((pico_sdk_tools / sub).glob("*/bin"), reverse=True):
                prepend_path_dir(bin_dir, target)
            for ver_dir in sorted((pico_sdk_tools / sub).glob("*"), reverse=True):
                if (ver_dir / ("ninja.exe" if sys.platform == "win32" else "ninja")).is_file():
                    prepend_path_dir(ver_dir, target)

    java_home = _discover_java_home(target)
    if java_home is not None:
        target.setdefault("JAVA_HOME", str(java_home))
        prepend_path_dir(java_home / "bin", target)


def _install_via_os_pkg(
    *,
    winget_ids: Sequence[str] = (),
    brew_pkgs: Sequence[str] = (),
    apt_pkgs: Sequence[str] = (),
    dnf_pkgs: Sequence[str] = (),
    pacman_pkgs: Sequence[str] = (),
    apk_pkgs: Sequence[str] = (),
    zypper_pkgs: Sequence[str] = (),
) -> bool:
    if sys.platform == "win32":
        if shutil.which("winget") is None or not winget_ids:
            return False
        ok = True
        for pkg_id in winget_ids:
            ok = _run_quiet([
                "winget", "install", "-e", "--id", pkg_id, "--silent",
                "--accept-package-agreements", "--accept-source-agreements",
            ]) and ok
        return ok
    if shutil.which("brew") is not None and brew_pkgs:
        return _run_quiet(["brew", "install", *brew_pkgs])
    is_root = hasattr(os, "geteuid") and os.geteuid() == 0
    sudo: list[str] = []
    if hasattr(os, "geteuid") and not is_root:
        if shutil.which("sudo") is None or not _probe_ok(["sudo", "-n", "true"], timeout=10):
            return False
        sudo = ["sudo", "-n"]
    if shutil.which("apt-get") is not None and apt_pkgs:
        _run_quiet([*sudo, "apt-get", "update", "-y"])
        return _run_quiet([*sudo, "env", "DEBIAN_FRONTEND=noninteractive", "apt-get", "install", "-y", *apt_pkgs])
    if shutil.which("dnf") is not None and dnf_pkgs:
        return _run_quiet([*sudo, "dnf", "install", "-y", *dnf_pkgs])
    if shutil.which("pacman") is not None and pacman_pkgs:
        return _run_quiet([*sudo, "pacman", "-Sy", "--noconfirm", *pacman_pkgs])
    if shutil.which("apk") is not None and apk_pkgs:
        return _run_quiet([*sudo, "apk", "add", "--no-cache", *apk_pkgs])
    if shutil.which("zypper") is not None and zypper_pkgs:
        return _run_quiet([*sudo, "zypper", "--non-interactive", "install", *zypper_pkgs])
    return False
