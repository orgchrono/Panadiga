"""Formatting and JSON emission helpers for PicoFW heartbeat & guided bench ops."""

from __future__ import annotations

import json
from pathlib import Path

from scripts.panadiga_cli_bridge import JsonDict


def split_lines(raw: str) -> list[str]:
    """Normalize CRLF/CR line endings into clean individual lines."""
    if not raw:
        return []
    return raw.replace("\r\n", "\n").replace("\r", "\n").splitlines()


def emit_json_payload(payload: JsonDict, json_target: str | None) -> None:
    """Emit structured JSON payload cleanly to stdout (`-`) or a destination file."""
    text = json.dumps(payload, indent=2, ensure_ascii=False)
    if json_target == "-":
        print(text)
    elif json_target is not None:
        out_path = Path(json_target)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(text + "\n", encoding="utf-8")
    else:
        print(text)


def _format_raw_block(lines: list[str], fallback_raw: str) -> list[str]:
    """Render raw multiline probe output with indentation and real line breaks."""
    source = lines if lines else split_lines(fallback_raw)
    return [f"  {line}" for line in source] if source else ["  (empty)"]


def format_report_human(payload: JsonDict) -> str:
    """Render heartbeat or guided telemetry as clean multiline human-readable text."""
    mode = str(payload.get("mode", "heartbeat"))
    out: list[str] = []
    if mode == "heartbeat":
        out.append(
            f"[HEARTBEAT] overall_health={payload.get('overall_health', 'UNKNOWN')} "
            f"baud={payload.get('baud', 115200)} samples={payload.get('sample_count', 0)}"
        )
        raw_samples = payload.get("samples", [])
        if isinstance(raw_samples, list):
            for entry in raw_samples:
                if not isinstance(entry, dict):
                    continue
                idx = entry.get("sample_index", "?")
                port = entry.get("port") or "(none)"
                vdd = entry.get("vdd_volts")
                vdd_str = f"{vdd:.2f}V" if isinstance(vdd, (int, float)) else "N/A"
                out.append(
                    f"\n--- Sample #{idx} port={port} ({entry.get('port_source', '')}) "
                    f"health={entry.get('health', '')} VDD={vdd_str} ---"
                )
                out.append(f"Detail: {entry.get('detail', '')}")
                ping_l = entry.get("ping_lines")
                ping_lines = [str(x) for x in ping_l] if isinstance(ping_l, list) else []
                out.append("PING:")
                out.extend(_format_raw_block(ping_lines, str(entry.get("ping_raw", ""))))
                st_l = entry.get("status_lines")
                st_lines = [str(x) for x in st_l] if isinstance(st_l, list) else []
                out.append("STATUS:")
                out.extend(_format_raw_block(st_lines, str(entry.get("status_raw", ""))))
        return "\n".join(out)

    out.append(
        f"[GUIDED] status={payload.get('status', '')} profile={payload.get('profile', '')} "
        f"port={payload.get('port') or '(none)'}"
    )
    if "reason" in payload:
        out.append(f"Reason: {payload['reason']}")
    steps_raw = payload.get("steps")
    if isinstance(steps_raw, list) and steps_raw:
        out.append(f"Steps: {', '.join(str(s) for s in steps_raw)}")
    if "cli_output" in payload:
        out.append("Output:")
        out.extend(_format_raw_block([], str(payload.get("cli_output", ""))))
    return "\n".join(out)
