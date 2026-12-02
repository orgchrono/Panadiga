"""PicoFW (P7501) heartbeat probe and read-only guided command dispatcher."""

from __future__ import annotations

import os
import sys

if __package__ in (None, ""):
    _here_hb = os.path.dirname(os.path.abspath(__file__))
    sys.path = [os.path.dirname(_here_hb), *(p for p in sys.path if os.path.abspath(p or ".") != _here_hb)]

import time
import subprocess
import re
import argparse
from collections.abc import Mapping
from dataclasses import asdict, dataclass
from types import MappingProxyType
from typing import Callable, Final, Sequence

from scripts.bench.protocol import validate_safe_bench_command
from scripts.panadiga_cli_bridge import JsonDict, JsonValue, resolve_panadiga_cli_prefix
from scripts.panadiga_ops import ROOT, build_env
from scripts.pico_heartbeat_format import (
    emit_json_payload as emit_json_payload,
    format_report_human as format_report_human,
    split_lines as _split_lines,
)
from scripts.pico_heartbeat_guard import (
    FORBIDDEN_TOKENS as FORBIDDEN_TOKENS,
    check_command_safety as check_command_safety,
    grade_heartbeat as grade_heartbeat,
)

SAFE_GUIDED_PROFILES: Final[Mapping[str, tuple[str, ...]]] = MappingProxyType(
    {
        "passive_triage": ("PING", "STATUS", "PINCHECK", "BUSDIAG"),
        "status_dcsr": ("PING", "STATUS"),
        "bus_health": ("PING", "PINCHECK", "BUSDIAG"),
    }
)

_LIST_PORT_RE: Final[re.Pattern[str]] = re.compile(
    r"^\s*Port:\s*(\S+)\s*\|\s*([^|]+?)\s*\|\s*VID:([0-9A-Fa-f]{4})\s+PID:([0-9A-Fa-f]{4})\s*\|\s*(.*)$",
    re.MULTILINE,
)
_VDD_RE: Final[re.Pattern[str]] = re.compile(r"VDD[:=]\s*([0-9]+(?:\.[0-9]+)?)\s*V", re.IGNORECASE)
_DCSR_RE: Final[re.Pattern[str]] = re.compile(r"DCSR:\s*(0x[0-9A-Fa-f]{8})", re.IGNORECASE)

CommandRunner = Callable[[Sequence[str]], tuple[int, str, str]]
BenchValidator = Callable[[str], str]


@dataclass(frozen=True)
class DetectedSerialPort:
    """One attached serial controller parsed from `panadiga pico list`."""

    port: str
    architecture: str
    vid: str
    pid: str
    description: str


@dataclass(frozen=True)
class HeartbeatSample:
    """Single heartbeat telemetry probe result with deterministic health grade."""

    sample_index: int
    port: str | None
    port_source: str
    ping_ok: bool
    vdd_volts: float | None
    dcsr_hex: str | None
    health: str
    detail: str
    ping_raw: str
    status_raw: str
    ping_lines: list[str]
    status_lines: list[str]


def default_cli_runner(args: Sequence[str]) -> tuple[int, str, str]:
    """Run a `panadiga` CLI subcommand and return `(returncode, stdout, stderr)`."""
    cmd = [*resolve_panadiga_cli_prefix(), *args]
    proc = subprocess.run(
        cmd,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        cwd=str(ROOT),
        env=build_env(),
        check=False,
    )
    return proc.returncode, proc.stdout, proc.stderr


def parse_pico_list_output(output: str) -> list[DetectedSerialPort]:
    """Parse `panadiga pico list` stdout into structured serial port records."""
    ports: list[DetectedSerialPort] = []
    for port, arch, vid, pid, desc in _LIST_PORT_RE.findall(output):
        ports.append(
            DetectedSerialPort(
                port=port.strip(),
                architecture=arch.strip(),
                vid=vid.upper(),
                pid=pid.upper(),
                description=desc.strip(),
            )
        )
    return ports


def discover_pico_port(
    explicit_port: str | None,
    *,
    runner: CommandRunner | None = None,
) -> tuple[str | None, str, list[DetectedSerialPort]]:
    """Resolve Pico serial port without hardcoding `COM10`, preferring VID `2E8A`."""
    if explicit_port is not None and explicit_port.strip():
        return explicit_port.strip(), "explicit", []
    active_runner = runner if runner is not None else default_cli_runner
    rc, stdout, _ = active_runner(["pico", "list"])
    if rc != 0:
        return None, "discovery_failed", []
    detected = parse_pico_list_output(stdout)
    if not detected:
        return None, "none_detected", []
    for entry in detected:
        if entry.vid == "2E8A":
            return entry.port, "auto_vid_2e8a", detected
    return detected[0].port, "auto_first_port", detected


def _probe_heartbeat_telemetry(
    resolved_port: str,
    *,
    baud: int,
    runner: CommandRunner,
) -> tuple[bool, float | None, str | None, str, str, str, str]:
    p_rc, p_out, p_err = runner(["pico", "ping", "-p", resolved_port, "--baud", str(baud)])
    s_rc, s_out, s_err = runner(["pico", "status", "-p", resolved_port, "--baud", str(baud)])
    ping_raw = (p_out or p_err).strip()
    status_raw = (s_out or s_err).strip()
    combined = f"{ping_raw}\n{status_raw}"
    ping_ok = "PONG" in combined.upper()
    vdd_match = _VDD_RE.search(combined)
    vdd_val = float(vdd_match.group(1)) if vdd_match else None
    dcsr_match = _DCSR_RE.search(combined)
    dcsr_val = dcsr_match.group(1).upper().replace("0X", "0x") if dcsr_match else None
    health, detail = grade_heartbeat(
        ping_ok=ping_ok,
        vdd_volts=vdd_val,
        dcsr_hex=dcsr_val,
        ping_rc=p_rc,
        status_rc=s_rc,
        combined_text=combined,
    )
    return ping_ok, vdd_val, dcsr_val, health, detail, ping_raw, status_raw


def run_heartbeat(
    *,
    port: str | None = None,
    baud: int = 115200,
    count: int = 1,
    interval_s: float = 0.0,
    runner: CommandRunner | None = None,
    sleep_fn: Callable[[float], None] = time.sleep,
) -> tuple[int, JsonDict]:
    """Execute 1..N Pico heartbeat samples and return `(exit_code, report_dict)`."""
    active_runner = runner if runner is not None else default_cli_runner
    samples: list[HeartbeatSample] = []
    worst_exit = 0
    iterations = max(1, count)

    for idx in range(iterations):
        resolved_port, port_source, detected = discover_pico_port(port, runner=active_runner)
        if resolved_port is None:
            samples.append(
                HeartbeatSample(
                    sample_index=idx + 1,
                    port=None,
                    port_source=port_source,
                    ping_ok=False,
                    vdd_volts=None,
                    dcsr_hex=None,
                    health="DISCONNECTED",
                    detail=f"No serial Pico port detected (candidates={len(detected)})",
                    ping_raw="",
                    status_raw="",
                    ping_lines=[],
                    status_lines=[],
                )
            )
            worst_exit = 2
        else:
            ping_ok, vdd_val, dcsr_val, health, detail, ping_raw, status_raw = (
                _probe_heartbeat_telemetry(resolved_port, baud=baud, runner=active_runner)
            )
            if health in {"DISCONNECTED", "OVERVOLTAGE_ABORT", "WDT_STALL"}:
                worst_exit = max(worst_exit, 2 if health == "OVERVOLTAGE_ABORT" else 1)
            samples.append(
                HeartbeatSample(
                    sample_index=idx + 1,
                    port=resolved_port,
                    port_source=port_source,
                    ping_ok=ping_ok,
                    vdd_volts=vdd_val,
                    dcsr_hex=dcsr_val,
                    health=health,
                    detail=detail,
                    ping_raw=ping_raw,
                    status_raw=status_raw,
                    ping_lines=_split_lines(ping_raw),
                    status_lines=_split_lines(status_raw),
                )
            )
            if health == "OVERVOLTAGE_ABORT":
                break
        if idx + 1 < iterations and interval_s > 0.0:
            sleep_fn(interval_s)

    report: JsonDict = {
        "mode": "heartbeat",
        "baud": baud,
        "sample_count": len(samples),
        "overall_health": samples[-1].health if samples else "DISCONNECTED",
        "samples": [asdict(item) for item in samples],
    }
    return worst_exit, report


def run_guided(
    *,
    profile: str,
    cmd: str | None = None,
    port: str | None = None,
    baud: int = 115200,
    dry_run: bool = False,
    runner: CommandRunner | None = None,
    validator: BenchValidator = validate_safe_bench_command,
) -> tuple[int, JsonDict]:
    """Validate and dispatch a read-only guided bench profile or single safe command."""
    active_runner = runner if runner is not None else default_cli_runner
    if profile not in SAFE_GUIDED_PROFILES:
        return 2, {
            "mode": "guided",
            "status": "INVALID_PROFILE",
            "profile": profile,
            "allowed_profiles": list[JsonValue](sorted(SAFE_GUIDED_PROFILES)),
        }

    steps_raw = list(SAFE_GUIDED_PROFILES[profile])
    if cmd is not None and cmd.strip():
        steps_raw.append(cmd.strip())

    validated_steps: list[str] = []
    for step in steps_raw:
        safe_ok, reason = check_command_safety(step)
        if not safe_ok:
            return 2, {
                "mode": "guided",
                "status": "SAFETY_DENIED",
                "profile": profile,
                "rejected_command": step,
                "reason": reason,
            }
        try:
            normalized = validator(step)
        except Exception as exc:
            return 2, {
                "mode": "guided",
                "status": "SAFETY_DENIED",
                "profile": profile,
                "rejected_command": step,
                "reason": f"SAFETY_DENIED: {exc}",
            }
        validated_steps.append(normalized)

    if dry_run:
        return 0, {
            "mode": "guided",
            "status": "DRY_RUN_READY",
            "profile": profile,
            "port": port,
            "baud": baud,
            "steps": list(validated_steps),
        }

    resolved_port, port_source, _ = discover_pico_port(port, runner=active_runner)
    if resolved_port is None:
        return 2, {
            "mode": "guided",
            "status": "DISCONNECTED",
            "profile": profile,
            "port": None,
            "port_source": port_source,
            "steps": list(validated_steps),
        }

    _, vdd_val, _, preflight_health, preflight_detail, _, status_raw = (
        _probe_heartbeat_telemetry(resolved_port, baud=baud, runner=active_runner)
    )
    if preflight_health != "ONLINE_HEALTHY":
        return 2, {
            "mode": "guided",
            "status": preflight_health,
            "detail": preflight_detail,
            "vdd_volts": vdd_val,
            "profile": profile,
            "port": resolved_port,
            "port_source": port_source,
            "steps": list(validated_steps),
            "cli_output": status_raw,
        }

    rc, out, err = active_runner(["pico", "status", "-p", resolved_port, "--baud", str(baud)])
    return (0 if rc == 0 else 1), {
        "mode": "guided",
        "status": "EXECUTED" if rc == 0 else "CLI_ERROR",
        "profile": profile,
        "port": resolved_port,
        "port_source": port_source,
        "steps": list(validated_steps),
        "cli_output": (out or err).strip(),
    }


def main(argv: Sequence[str] | None = None) -> int:
    """CLI entrypoint for PicoFW (P7501) heartbeat probing and safe guided execution."""
    parser = argparse.ArgumentParser(
        description="Panadiga PicoFW (P7501) heartbeat monitor and read-only guided ops."
    )
    parser.add_argument("--mode", choices=("heartbeat", "guided"), default="heartbeat")
    parser.add_argument("--port", default=None, help="Explicit serial port override (e.g. /dev/ttyACM0)")
    parser.add_argument("--baud", type=int, default=115200)
    parser.add_argument("--count", type=int, default=1)
    parser.add_argument("--interval-s", type=float, default=0.0)
    parser.add_argument(
        "--profile",
        choices=tuple(sorted(SAFE_GUIDED_PROFILES)),
        default="passive_triage",
    )
    parser.add_argument("--cmd", default=None, help="Additional read-only bench command to validate")
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument(
        "--format",
        choices=("text", "json"),
        default="text",
        help="Console output format when --json path is not given (default: text)",
    )
    parser.add_argument(
        "--json",
        default=None,
        help="Optional JSON output file path or '-' for JSON stdout",
    )
    args = parser.parse_args(argv)

    if args.mode == "heartbeat":
        code, payload = run_heartbeat(
            port=args.port,
            baud=args.baud,
            count=args.count,
            interval_s=args.interval_s,
        )
    else:
        code, payload = run_guided(
            profile=args.profile,
            cmd=args.cmd,
            port=args.port,
            baud=args.baud,
            dry_run=args.dry_run,
        )
    if args.json is not None or args.format == "json":
        emit_json_payload(payload, args.json or "-")
    else:
        print(format_report_human(payload))
    return code


if __name__ == "__main__":
    raise SystemExit(main())
