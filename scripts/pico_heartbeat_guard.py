"""Pure safety guards, UART tunnel hex decoders, and deterministic heartbeat grading for PicoFW."""

from __future__ import annotations

import re
from typing import Final, Sequence

from scripts.bench.protocol import SAFE_BENCH_COMMANDS
from scripts.profiles_types import FORBIDDEN_BENCH_TOKENS

FORBIDDEN_TOKENS: Final[tuple[str, ...]] = tuple(
    dict.fromkeys(
        (
            *FORBIDDEN_BENCH_TOKENS,
            "CONFIRM_UPPER_NOR",
            "0XC000100C",
            "0XC000_100C",
            "0X50409DF2",
            "0X50409E65",
            "BGO_WRITE",
            "NVRAM_WRITE",
            "M80",
            "X80",
            "MEMW",
            "W32",
            "W16",
            "W8",
            "JOB",
        )
    )
)

_WRITE_VERB_WORDS: Final[frozenset[str]] = frozenset(
    {
        "MW",
        "MB",
        "MH",
        "WB",
        "WH",
        "WW",
        "PW",
        "PB",
        "PH",
        "PO",
        "EB",
        "EW",
        "SW",
        "FORMAT",
        "JUMP",
        "PANAMON_TXN",
        "NORUNLOCK",
        "QRCMD",
    }
)
_LETHAL_MMIO_RANGES: Final[tuple[tuple[int, int], ...]] = (
    (0xC000_100C, 0xC000_1010),
    (0xDC0F_0000, 0xDC0F_0010),
)
_WDT_RECOVERY_NONZERO_RE: Final[re.Pattern[str]] = re.compile(r"\bWDT_RECOVERIES=[1-9]\d*\b")


def _parse_hex_addr_token(tok: str) -> int | None:
    clean = tok.strip().replace("_", "")
    if clean.startswith("0X"):
        raw = clean[2:]
        if not raw or len(raw) > 8 or any(c not in "0123456789ABCDEF" for c in raw):
            return None
        return int(raw, 16)
    if 6 <= len(clean) <= 8 and all(c in "0123456789ABCDEF" for c in clean):
        return int(clean, 16)
    return None


def _parse_span_len_token(tok: str) -> int | None:
    clean = tok.strip().replace("_", "")
    if not clean:
        return None
    if clean.startswith("0X"):
        raw = clean[2:]
        if not raw or len(raw) > 8 or any(c not in "0123456789ABCDEF" for c in raw):
            return None
        return min(int(raw, 16), 0x10000)
    if clean.isdigit():
        return min(int(clean, 10), 0x10000)
    if len(clean) <= 4 and all(c in "0123456789ABCDEF" for c in clean):
        return min(int(clean, 16), 0x10000)
    return None


def _contains_lethal_am34_address(tokens: Sequence[str]) -> bool:
    for idx, tok in enumerate(tokens):
        addr = _parse_hex_addr_token(tok)
        if addr is None:
            continue
        span_len = 4
        if idx + 1 < len(tokens):
            parsed_len = _parse_span_len_token(tokens[idx + 1])
            if parsed_len is not None and parsed_len > 0:
                span_len = max(span_len, parsed_len)
        end = addr + span_len
        for lo, hi in _LETHAL_MMIO_RANGES:
            if addr < hi and end > lo:
                return True
    return False


def _extract_waittx_hex_token(cmd_trimmed: str) -> str | None:
    quote_parts = cmd_trimmed.split('"')
    if len(quote_parts) >= 3:
        tail = quote_parts[2].strip().split()
        return tail[0] if tail else None
    tokens = cmd_trimmed.split()
    return tokens[4] if len(tokens) >= 5 else None


def _decode_strict_hex_upper(raw_hex: str) -> str | None:
    if not raw_hex or len(raw_hex) % 2 != 0:
        return None
    if not all(ch in "0123456789abcdefABCDEF" for ch in raw_hex):
        return None
    try:
        return bytes.fromhex(raw_hex).decode("ascii", errors="ignore").upper()
    except ValueError:
        return None


def _decode_uart_hex_payloads_upper(head: str, normalized_cmd: str) -> tuple[bool, list[str]]:
    tokens = normalized_cmd.upper().split()
    if head == "UARTTXHEX":
        if len(tokens) < 2:
            return True, []
        raw_hex = tokens[1].removeprefix("LOW:")
        if raw_hex in {"", "BRK", "BREAK"}:
            return True, []
        decoded = _decode_strict_hex_upper(raw_hex)
        return (True, [decoded]) if decoded is not None else (False, [])
    if head == "WAITTX":
        tok = _extract_waittx_hex_token(normalized_cmd)
        if tok is None or tok.upper() in {"", "BRK", "BREAK"}:
            return True, []
        decoded = _decode_strict_hex_upper(tok)
        return (True, [decoded]) if decoded is not None else (False, [])
    if head == "PANARSP":
        decoded_chunks: list[str] = []
        for tok in tokens[1:]:
            if tok.startswith("HEX:"):
                decoded = _decode_strict_hex_upper(tok[4:])
                if decoded is None:
                    return False, []
                decoded_chunks.append(decoded)
        return True, decoded_chunks
    return True, []


def check_command_safety(cmd: str) -> tuple[bool, str]:
    """Hard-block destructive/MMIO-unsafe tokens with explicit `SAFETY_DENIED` verdict."""
    normalized = cmd.strip()
    if not normalized:
        return False, "SAFETY_DENIED: empty command"
    upper_full = normalized.upper()
    upper_tokens = [tok for tok in re.split(r"[\s,;:=]+", upper_full) if tok]
    head = upper_full.split()[0]
    if head not in SAFE_BENCH_COMMANDS:
        return False, f"SAFETY_DENIED: command '{head}' is outside SAFE_BENCH_COMMANDS"
    hex_ok, decoded_list = _decode_uart_hex_payloads_upper(head, normalized)
    if not hex_ok:
        return False, f"SAFETY_DENIED: invalid hex payload in '{normalized}'"
    candidates: list[tuple[str, list[str]]] = [(upper_full, upper_tokens)]
    for decoded_upper in decoded_list:
        candidates.append((decoded_upper, [t for t in re.split(r"[\s,;:=]+", decoded_upper) if t]))
    for candidate_full, candidate_toks in candidates:
        for bad in FORBIDDEN_TOKENS:
            if bad in candidate_toks or bad in candidate_full:
                return False, f"SAFETY_DENIED: forbidden token '{bad}' in command '{normalized}'"
        if _contains_lethal_am34_address(candidate_toks):
            return False, f"SAFETY_DENIED: lethal AM34 MMIO span in command '{normalized}'"
        if head in {"UARTSEND", "UARTTXHEX", "WAITTX", "PANARSP", "DIAGWATCH"} and any(
            t.lstrip("$") in _WRITE_VERB_WORDS or t.startswith(("$M", "$X"))
            for t in candidate_toks
        ):
            return False, f"SAFETY_DENIED: write-intent payload in '{normalized}'"
    return True, f"ALLOWED:{normalized}"


def grade_heartbeat(
    *,
    ping_ok: bool,
    vdd_volts: float | None,
    dcsr_hex: str | None,
    ping_rc: int,
    status_rc: int,
    combined_text: str,
) -> tuple[str, str]:
    """Classify target bench telemetry into deterministic health state."""
    if vdd_volts is not None and vdd_volts >= 3.45:
        return "OVERVOLTAGE_ABORT", f"Target VDD {vdd_volts:.2f}V reached/exceeded 3.45V safety ceiling"
    upper = combined_text.upper()
    wdt_fault = (
        ("STALL" in upper)
        or ("WDT_STALL" in upper)
        or ("WDT_TRIP" in upper)
        or ("WATCHDOG TIMEOUT" in upper)
        or ("REBOOT_SRC=WDT" in upper)
        or (_WDT_RECOVERY_NONZERO_RE.search(upper) is not None)
        or ("TIMEOUT" in upper and not ping_ok)
    )
    if wdt_fault:
        return "WDT_STALL", "Probe or target reported stall/watchdog timeout"
    if ping_rc != 0 or not ping_ok:
        return "DISCONNECTED", "Pico did not reply with PONG"
    if "NSW5V=0" in upper or "FAULT_LATCH=1" in upper:
        return "TARGET_OFF_OR_STANDBY", "STANDBY_GATE_STOP: NSW5V=0 or fault_latch=1 in STATUS"
    if dcsr_hex is not None and dcsr_hex.upper() == "0XFFFFFFFF":
        return "TARGET_OFF_OR_STANDBY", "DCSR=0xFFFFFFFF (target off or STANDBY / UART disconnected)"
    if vdd_volts is not None and vdd_volts < 2.50:
        return "TARGET_OFF_OR_STANDBY", f"VDD={vdd_volts:.2f}V (< 2.50V Standby/off)"
    if status_rc != 0 and vdd_volts is None:
        return "WDT_STALL", "PONG ok but STATUS/DCSR query returned non-zero without VDD"
    if vdd_volts is not None and 2.50 <= vdd_volts < 3.45 and "NSW5V=1" in upper:
        return "ONLINE_HEALTHY", f"PONG ok, NSW5V=1, VDD={vdd_volts:.2f}V in 2.50..3.45V LVTTL window"
    return "TARGET_OFF_OR_STANDBY", "PONG ok without NSW5V=1 and valid 2.50..3.45V VDD sense"
