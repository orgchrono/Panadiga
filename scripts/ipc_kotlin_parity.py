"""Deterministic 3-way Rust <-> TypeScript <-> Kotlin parity checks for Android bridges & P7501 guards."""

from __future__ import annotations

from pathlib import Path
import re
from typing import Final

_KOTLIN_BASE: Final[str] = "apps/desktop/src-tauri/gen/android/app/src/main/java/com/panasonic/diga/engineering"
_KT_GUARD_REL: Final[str] = f"{_KOTLIN_BASE}/AndroidPicoGuard.kt"
_KT_BRIDGE_REL: Final[str] = f"{_KOTLIN_BASE}/AndroidPicoBridge.kt"
_KT_NONCE_REL: Final[str] = f"{_KOTLIN_BASE}/AndroidPicoNonceStore.kt"
_KT_IR_BRIDGE_REL: Final[str] = f"{_KOTLIN_BASE}/ir/AndroidIrBridge.kt"

_RS_POLICY_REL: Final[str] = "crates/panadiga-core/src/pico/bench_decoders/command_policy.rs"
_RS_TELEMETRY_REL: Final[str] = "crates/panadiga-core/src/pico/bench_decoders/telemetry.rs"
_RS_HEADER_MOD_REL: Final[str] = "crates/panadiga-core/src/ssot/pico_header/mod.rs"
_RS_NONCE_REL: Final[str] = "crates/panadiga-bench/src/nonce.rs"
_TS_SSOT_REL: Final[str] = "apps/desktop/src/models/generated/ssot.ts"
_TS_PHYS_REL: Final[str] = "apps/desktop/src/constants/hardwareSpecs/physicalConstants.ts"
_TS_GUARD_REL: Final[str] = "apps/desktop/src/utils/picoCommandGuard.ts"
_TS_TOKENS_REL: Final[str] = "apps/desktop/src/utils/picoCommandTokens.ts"
_TS_HOST_BRIDGE_REL: Final[str] = "apps/desktop/src/services/hostBridge.ts"

_QUOTED_STR_RE: Final[re.Pattern[str]] = re.compile(r'["\']([^"\']+)["\']')
_KT_SET_RE_TMPL: Final[str] = r"(?:val|private\s+val)\s+{name}\s*=\s*setOf\((.*?)\)"
_KT_JS_IFACE_RE: Final[re.Pattern[str]] = re.compile(r"@JavascriptInterface\s+fun\s+([A-Za-z_]\w*)\s*\(")


def _extract_quoted(blob: str) -> set[str]:
    return set(_QUOTED_STR_RE.findall(blob))


def _extract_block(text: str, pattern: str, flags: int = re.DOTALL) -> str | None:
    m = re.search(pattern, text, flags)
    return m.group(1) if m is not None else None


def _extract_ts_interface_methods(text: str, iface_name: str) -> set[str] | None:
    block = _extract_block(text, rf"export\s+interface\s+{re.escape(iface_name)}\s*\{{(.*?)\}}")
    if block is None:
        return None
    return set(re.findall(r"^\s*([A-Za-z_]\w*)\??\s*\(", block, re.MULTILINE))


def _check_command_heads_and_constants(
    violations: list[str],
    kt_guard: str,
    rs_header: str,
    ts_ssot: str,
    ts_phys: str,
) -> None:
    kt_heads_blk = _extract_block(kt_guard, _KT_SET_RE_TMPL.format(name="ALLOWED_PICO_COMMAND_HEADS"))
    ts_ids_blk = _extract_block(ts_ssot, r"export\s+const\s+PICO_COMMAND_IDS\s*=\s*\[(.*?)\]\s*as\s+const")
    ts_alias_blk = _extract_block(
        ts_phys, r"PICO_CONSOLE_ALIAS_COMMANDS[^=]*=\s*Object\.freeze\(\[(.*?)\]\)"
    )
    if kt_heads_blk is None or ts_ids_blk is None or ts_alias_blk is None:
        violations.append("AndroidPicoGuard.kt: failed parsing ALLOWED_PICO_COMMAND_HEADS or TS SSOT heads")
        return
    kt_heads = _extract_quoted(kt_heads_blk)
    expected_heads = _extract_quoted(ts_ids_blk) | _extract_quoted(ts_alias_blk)
    if kt_heads != expected_heads:
        missing = sorted(expected_heads - kt_heads)
        extra = sorted(kt_heads - expected_heads)
        violations.append(
            f"AndroidPicoGuard.kt: ALLOWED_PICO_COMMAND_HEADS drift (missing={missing}, extra={extra})"
        )

    for label, kt_lit, rs_sym in (
        ("PICO_CLI_LINE_MAX_CHARS", "PICO_CLI_LINE_MAX_CHARS = 512", "P7501_CLI_LINE_MAX_SSOT: u32 = 512"),
        ("AM34 lethal 0xC000100C", "0xC000100CL", "C000100C"),
        ("AM34 lethal 0xDC0F0000", "0xDC0F0000L", "0xDC0F_0000"),
    ):
        if kt_lit not in kt_guard:
            violations.append(f"AndroidPicoGuard.kt: missing constant/check '{kt_lit}' ({label})")
        if rs_sym not in rs_header and rs_sym != "C000100C":
            violations.append(f"pico_header/mod.rs: missing constant '{rs_sym}' ({label})")

    for kt_const in (
        "CS0_CACHED_BASE = 0x80000000L",
        "CS0_UNCACHED_BASE = 0x84000000L",
        "CS0_PRIMARY_SPAN_8MB = 0x00800000L",
        "IPL_LAYER1_SPAN_256K = 0x00040000L",
    ):
        if kt_const not in kt_guard:
            violations.append(f"AndroidPicoGuard.kt: missing geometry constant '{kt_const}'")


def _check_nonce_and_write_policy(
    violations: list[str],
    kt_guard: str,
    kt_nonce: str,
    rs_tele: str,
    rs_pol: str,
    rs_nonce: str,
    ts_guard: str,
    ts_tok: str,
) -> None:
    rs_always_blk = _extract_block(rs_tele, r"fn interactive_pico_command_requires_nonce.*?if matches!\(\s*head,\s*(.*?)\)\s*\{")
    ts_always_blk = _extract_block(ts_guard, r"const ALWAYS_NONCE_VERBS[^=]*=\s*\[(.*?)\]")
    kt_always_blk = _extract_block(
        kt_guard, r"fun commandRequiresNativeNonce.*?if\s*\(\s*head\s+in\s+setOf\(([^)]+)\)"
    )
    if rs_always_blk is None or ts_always_blk is None or kt_always_blk is None:
        violations.append("ipc_kotlin_parity: failed extracting ALWAYS_NONCE_VERBS across Rust/TS/Kotlin")
    else:
        rs_v = _extract_quoted(rs_always_blk)
        ts_v = _extract_quoted(ts_always_blk)
        kt_v = _extract_quoted(kt_always_blk)
        if not (rs_v == ts_v == kt_v):
            violations.append(
                f"ALWAYS_NONCE_VERBS 3-way drift: rs-kt={sorted(rs_v ^ kt_v)}, rs-ts={sorted(rs_v ^ ts_v)}"
            )

    for head, rs_name, ts_name in (
        ("VAULT", "VAULT", "VAULT_RO_SUBS"),
        ("EEPROM", "EEPROM", "EEPROM_RO_SUBS"),
        ("PAYLOAD", "PAYLOAD", "PAYLOAD_RO_SUBS"),
        ("RECIPE", "RECIPE", "RECIPE_RO_SUBS"),
    ):
        rs_b = _extract_block(rs_tele, rf'"{rs_name}"\s*=>.*?Some\(([^)]+)\)')
        ts_b = _extract_block(ts_guard, rf"const {ts_name}[^=]*=\s*\[(.*?)\]")
        kt_b = _extract_block(kt_guard, rf'"{head}"\s*->.*?setOf\(([^)]+)\)')
        if rs_b is None or ts_b is None or kt_b is None:
            violations.append(f"ipc_kotlin_parity: failed extracting RO subcommands for {head}")
        elif not (_extract_quoted(rs_b) == _extract_quoted(ts_b) == _extract_quoted(kt_b)):
            violations.append(f"ipc_kotlin_parity: RO subcommand 3-way drift for {head}")

    rs_verbs_b = _extract_block(rs_pol, r"pub\(super\)\s+fn\s+payload_has_write_intent.*?matches!\(\s*w_bare,\s*(.*?)\)\s*\|\|")
    ts_verbs_b = _extract_block(ts_tok, r"const WRITE_PAYLOAD_WORDS[^=]*=\s*Object\.freeze\(\[(.*?)\]\)")
    kt_verbs_b = _extract_block(kt_guard, r"val writeVerbs\s*=\s*setOf\((.*?)\)")
    if rs_verbs_b is None or ts_verbs_b is None or kt_verbs_b is None:
        violations.append("ipc_kotlin_parity: failed extracting write-intent verb sets")
    else:
        rs_w = _extract_quoted(rs_verbs_b)
        ts_w = _extract_quoted(ts_verbs_b)
        kt_w = _extract_quoted(kt_verbs_b)
        if rs_w != ts_w:
            violations.append(f"ipc_kotlin_parity: Rust/TS writeVerbs drift ({sorted(rs_w ^ ts_w)})")
        missing_kt = sorted(rs_w - kt_w)
        if missing_kt:
            violations.append(f"AndroidPicoGuard.kt: missing Rust writeVerbs {missing_kt}")

    if '"panadiga-nonce-v1:' not in kt_nonce or 'b"panadiga-nonce-v1:"' not in rs_nonce:
        violations.append("AndroidPicoNonceStore.kt: missing canonical panadiga-nonce-v1 domain tag")


def _check_js_interfaces(
    violations: list[str],
    kt_bridge: str,
    kt_ir_bridge: str,
    ts_host_bridge: str,
) -> None:
    for kt_label, kt_src, ts_iface in (
        ("AndroidPicoBridge.kt", kt_bridge, "RawAndroidBridge"),
        ("AndroidIrBridge.kt", kt_ir_bridge, "RawAndroidIrBridge"),
    ):
        kt_methods = set(_KT_JS_IFACE_RE.findall(kt_src))
        ts_methods = _extract_ts_interface_methods(ts_host_bridge, ts_iface)
        if not kt_methods or ts_methods is None:
            violations.append(f"{kt_label}: failed extracting @JavascriptInterface or {ts_iface}")
            continue
        if kt_methods != ts_methods:
            missing_kt = sorted(ts_methods - kt_methods)
            missing_ts = sorted(kt_methods - ts_methods)
            violations.append(
                f"{kt_label} <-> {ts_iface}: method drift (missing_in_kotlin={missing_kt}, missing_in_ts={missing_ts})"
            )


def check_kotlin_bridge_and_guard_parity(root: Path) -> tuple[str, ...]:
    """Verify 3-way Rust <-> TypeScript <-> Android Kotlin parity for bridges, nonces, and P7501 guards."""
    rels = (
        _KT_GUARD_REL,
        _KT_BRIDGE_REL,
        _KT_NONCE_REL,
        _KT_IR_BRIDGE_REL,
        _RS_POLICY_REL,
        _RS_TELEMETRY_REL,
        _RS_HEADER_MOD_REL,
        _RS_NONCE_REL,
        _TS_SSOT_REL,
        _TS_PHYS_REL,
        _TS_GUARD_REL,
        _TS_TOKENS_REL,
        _TS_HOST_BRIDGE_REL,
    )
    paths = {rel: root / rel for rel in rels}
    if not any(p.is_file() for p in paths.values()):
        return ()
    missing = [rel for rel, p in paths.items() if not p.is_file()]
    if missing:
        return tuple(f"{rel}: missing required 3-way Kotlin parity file" for rel in missing)

    texts = {rel: p.read_text(encoding="utf-8", errors="ignore") for rel, p in paths.items()}
    violations: list[str] = []
    _check_command_heads_and_constants(
        violations,
        texts[_KT_GUARD_REL],
        texts[_RS_HEADER_MOD_REL],
        texts[_TS_SSOT_REL],
        texts[_TS_PHYS_REL],
    )
    _check_nonce_and_write_policy(
        violations,
        texts[_KT_GUARD_REL],
        texts[_KT_NONCE_REL],
        texts[_RS_TELEMETRY_REL],
        texts[_RS_POLICY_REL],
        texts[_RS_NONCE_REL],
        texts[_TS_GUARD_REL],
        texts[_TS_TOKENS_REL],
    )
    _check_js_interfaces(
        violations,
        texts[_KT_BRIDGE_REL],
        texts[_KT_IR_BRIDGE_REL],
        texts[_TS_HOST_BRIDGE_REL],
    )
    return tuple(violations)
