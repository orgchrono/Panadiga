"""Rust <-> TypeScript IPC wire contract and mock parity validation."""

from __future__ import annotations

from pathlib import Path
import re
from typing import Final

from scripts.ipc_wire_parity_specs import (
    IPC_ENUM_CONTRACTS as IPC_ENUM_CONTRACTS,
    IPC_WIRE_CONTRACTS as IPC_WIRE_CONTRACTS,
)

_RUST_FIELD_RE: Final[re.Pattern[str]] = re.compile(r"pub\s+(\w+)\s*:\s*([^,]+)")
_RUST_ENUM_VARIANT_RE: Final[re.Pattern[str]] = re.compile(r"^([A-Za-z_]\w*)")
_SERDE_RENAME_RE: Final[re.Pattern[str]] = re.compile(r'rename\s*=\s*"([^"]+)"')
_SERDE_RENAME_ALL_RE: Final[re.Pattern[str]] = re.compile(r'rename_all\s*=\s*"([^"]+)"')
_TS_FIELD_RE: Final[re.Pattern[str]] = re.compile(r"(?:readonly\s+)?(\w+)(\??)\s*:")
_QUOTED_LIT_RE: Final[re.Pattern[str]] = re.compile(r"""['"]([^'"]+)['"]""")
_MOCK_SD_ROLE_RE: Final[re.Pattern[str]] = re.compile(r"""drive_role\s*:\s*['"]SdCard['"]""")
_MOCK_STALE_HDD_TARGET_RE: Final[re.Pattern[str]] = re.compile(r"\btarget_hdd_gb\b")
_MOCK_FLASH_SD_BLOCK_RE: Final[re.Pattern[str]] = re.compile(
    r"case\s+'flash_sd_recovery_card_command':.*?files:\s*\[(.*?)\],\s*emu_gate:",
    re.DOTALL,
)
_BGO_TRAP_HEX_RE: Final[re.Pattern[str]] = re.compile(r"\b0x(?:801a_?0000|8047_?0000)\b", re.IGNORECASE)


def _to_camel_case(name: str) -> str:
    parts = name.split("_")
    return parts[0] + "".join(p[:1].upper() + p[1:] for p in parts[1:] if p)


def _extract_struct_attrs(source_text: str, start_idx: int) -> list[str]:
    attrs: list[str] = []
    for raw in reversed(source_text[:start_idx].splitlines()):
        stripped = raw.strip()
        if not stripped:
            break
        if stripped.startswith("#[") or stripped.startswith("//"):
            attrs.append(stripped)
        else:
            break
    return attrs


def _extract_brace_body(text: str, start_pos: int) -> str | None:
    depth = 1
    pos = start_pos
    while pos < len(text) and depth > 0:
        ch = text[pos]
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
        pos += 1
    return text[start_pos : pos - 1] if depth == 0 else None


def _extract_rust_wire_fields(
    text: str,
    struct_name: str,
    seen: set[str] | None = None,
    extra_texts: tuple[str, ...] = (),
) -> set[str] | None:
    visited = set() if seen is None else seen
    if struct_name in visited:
        return set()
    visited.add(struct_name)
    match = re.search(rf"pub\s+struct\s+{re.escape(struct_name)}\s*\{{", text)
    source_text = text
    if match is None:
        for extra in extra_texts:
            cand = re.search(rf"pub\s+struct\s+{re.escape(struct_name)}\s*\{{", extra)
            if cand is not None:
                match = cand
                source_text = extra
                break
    if match is None:
        return None
    struct_attrs = _extract_struct_attrs(source_text, match.start())
    camel_case = any('rename_all = "camelCase"' in attr for attr in struct_attrs)
    body = _extract_brace_body(source_text, match.end())
    if body is None:
        return None
    fields: set[str] = set()
    pending_attrs: list[str] = []
    for raw in body.splitlines():
        line = raw.split("//", 1)[0].strip()
        if not line:
            continue
        if line.startswith("#["):
            pending_attrs.append(line)
            continue
        fm = _RUST_FIELD_RE.match(line)
        if fm is None:
            pending_attrs.clear()
            continue
        attr_blob = " ".join(pending_attrs)
        pending_attrs.clear()
        if "serde(skip)" in attr_blob:
            continue
        fname, ftype = fm.group(1), fm.group(2).strip()
        if "flatten" in attr_blob:
            nested = _extract_rust_wire_fields(source_text, ftype, visited, extra_texts=extra_texts)
            if nested is not None:
                fields.update(nested)
                continue
        rm = _SERDE_RENAME_RE.search(attr_blob)
        if rm is not None:
            fields.add(rm.group(1))
        else:
            fields.add(_to_camel_case(fname) if camel_case else fname)
    return fields


def _apply_serde_rename_all(variant: str, policy: str | None) -> str:
    if not policy or policy == "PascalCase":
        return variant
    snake = re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", variant)
    if policy == "snake_case":
        return snake.lower()
    if policy == "SCREAMING_SNAKE_CASE":
        return snake.upper()
    if policy == "lowercase":
        return variant.lower()
    if policy == "UPPERCASE":
        return variant.upper()
    if policy == "camelCase":
        return variant[:1].lower() + variant[1:]
    return variant


def _extract_rust_enum_wire_variants(text: str, enum_name: str) -> set[str] | None:
    match = re.search(rf"pub\s+enum\s+{re.escape(enum_name)}\s*\{{", text)
    if match is None:
        return None
    enum_attrs = " ".join(_extract_struct_attrs(text, match.start()))
    rm_all = _SERDE_RENAME_ALL_RE.search(enum_attrs)
    rename_policy = rm_all.group(1) if rm_all is not None else None
    body = _extract_brace_body(text, match.end())
    if body is None:
        return None
    variants: set[str] = set()
    pending_attrs: list[str] = []
    paren_depth = 0
    brace_depth = 0
    for raw in body.splitlines():
        line = raw.split("//", 1)[0].strip()
        if not line:
            continue
        if brace_depth == 0 and paren_depth == 0:
            if line.startswith("#["):
                pending_attrs.append(line)
                continue
            vm = _RUST_ENUM_VARIANT_RE.match(line)
            if vm is not None:
                attr_blob = " ".join(pending_attrs)
                pending_attrs.clear()
                if "serde(skip)" not in attr_blob:
                    rm = _SERDE_RENAME_RE.search(attr_blob)
                    variants.add(
                        rm.group(1)
                        if rm is not None
                        else _apply_serde_rename_all(vm.group(1), rename_policy)
                    )
        paren_depth = max(0, paren_depth + line.count("(") - line.count(")"))
        brace_depth = max(0, brace_depth + line.count("{") - line.count("}"))
    return variants


def _extract_ts_union_enum_values(text: str, type_name: str) -> set[str] | None:
    match = re.search(rf"export\s+type\s+{re.escape(type_name)}\s*=\s*(.*?);", text, re.DOTALL)
    if match is None:
        return None
    vals = set(_QUOTED_LIT_RE.findall(match.group(1)))
    return vals if vals else None


def _extract_ts_interface_fields(
    text: str, iface_name: str, seen: set[str] | None = None
) -> dict[str, bool] | None:
    visited = set() if seen is None else seen
    if iface_name in visited:
        return {}
    visited.add(iface_name)
    match = re.search(
        rf"(?:export\s+)?interface\s+{re.escape(iface_name)}(?:\s+extends\s+([^{{]+))?\s*\{{",
        text,
    )
    if match is None:
        return None
    pos = match.end()
    depth = 1
    cur: list[str] = []
    fields: dict[str, bool] = {}
    if match.group(1):
        for base in match.group(1).split(","):
            base_name = base.strip().split("<", 1)[0].strip()
            if base_name:
                inherited = _extract_ts_interface_fields(text, base_name, visited)
                if inherited is not None:
                    fields.update(inherited)

    def _flush() -> None:
        line = "".join(cur).split("//", 1)[0].strip()
        cur.clear()
        for part in line.split(";"):
            fm = _TS_FIELD_RE.match(part.strip())
            if fm is not None:
                fields[fm.group(1)] = fm.group(2) == ""

    while pos < len(text) and depth > 0:
        ch = text[pos]
        if ch == "{":
            depth += 1
            cur.append(ch)
        elif ch == "}":
            depth -= 1
            if depth == 0:
                _flush()
            else:
                cur.append(ch)
        elif ch == "\n" and depth == 1:
            _flush()
        elif depth == 1:
            cur.append(ch)
        pos += 1
    return fields if depth == 0 else None


def check_ipc_wire_contract_parity(root: Path) -> tuple[str, ...]:
    """Verify Rust Serialize wire field parity against TypeScript DTO interfaces and mocks."""
    from scripts.ipc_kotlin_parity import check_kotlin_bridge_and_guard_parity

    violations: list[str] = []
    unbrick_dto_path = root / "apps/desktop/src-tauri/src/commands/unbrick_dto.rs"
    extra_rust_texts = (
        (unbrick_dto_path.read_text(encoding="utf-8", errors="ignore"),)
        if unbrick_dto_path.is_file()
        else ()
    )
    for rs_rel, rs_name, ts_rel, ts_name in IPC_WIRE_CONTRACTS:
        rs_path, ts_path = root / rs_rel, root / ts_rel
        if not rs_path.is_file() and not ts_path.is_file():
            continue
        if not rs_path.is_file() or not ts_path.is_file():
            violations.append(f"{rs_name}: missing contract file ({rs_rel} <-> {ts_rel})")
            continue
        rs_fields = _extract_rust_wire_fields(
            rs_path.read_text(encoding="utf-8", errors="ignore"),
            rs_name,
            extra_texts=extra_rust_texts,
        )
        ts_fields = _extract_ts_interface_fields(ts_path.read_text(encoding="utf-8", errors="ignore"), ts_name)
        if rs_fields is None or ts_fields is None:
            violations.append(f"{rs_name}: failed parsing struct/interface ({rs_rel} <-> {ts_rel})")
            continue
        missing_in_ts = sorted(rs_fields - set(ts_fields))
        if missing_in_ts:
            violations.append(f"{ts_rel}: {ts_name} missing Rust fields {missing_in_ts}")
        req_ts_missing = sorted(k for k, req in ts_fields.items() if req and k not in rs_fields)
        if req_ts_missing:
            violations.append(f"{ts_rel}: {ts_name} required fields absent in Rust {req_ts_missing}")

    for rs_rel, rs_enum, ts_rel, ts_enum in IPC_ENUM_CONTRACTS:
        rs_path, ts_path = root / rs_rel, root / ts_rel
        if not rs_path.is_file() or not ts_path.is_file():
            violations.append(f"{rs_enum}: missing enum contract file ({rs_rel} <-> {ts_rel})")
            continue
        rs_vars = _extract_rust_enum_wire_variants(
            rs_path.read_text(encoding="utf-8", errors="ignore"),
            rs_enum,
        )
        ts_vars = _extract_ts_union_enum_values(
            ts_path.read_text(encoding="utf-8", errors="ignore"),
            ts_enum,
        )
        if rs_vars is None or ts_vars is None:
            violations.append(f"{rs_enum}: failed parsing enum/type ({rs_rel} <-> {ts_rel})")
            continue
        missing_vars = sorted(rs_vars - ts_vars)
        extra_vars = sorted(ts_vars - rs_vars)
        if missing_vars:
            violations.append(f"{ts_rel}: {ts_enum} missing Rust variants {missing_vars}")
        if extra_vars:
            violations.append(f"{ts_rel}: {ts_enum} extra variants absent in Rust {extra_vars}")

    mock_path = root / "apps/desktop/src/test/mocks/mockUnbrickHandlers.ts"
    if mock_path.is_file():
        mock_text = mock_path.read_text(encoding="utf-8", errors="ignore")
        if _MOCK_SD_ROLE_RE.search(mock_text):
            violations.append("mockUnbrickHandlers.ts: forbidden PascalCase drive_role 'SdCard' (use 'sd_card')")
        if _MOCK_STALE_HDD_TARGET_RE.search(mock_text):
            violations.append(
                "mockUnbrickHandlers.ts: stale 'target_hdd_gb' instead of 'hdd_target_gb'/'hddTargetGb'"
            )
        sd_files_match = _MOCK_FLASH_SD_BLOCK_RE.search(mock_text)
        if sd_files_match is not None and "sector_count" in sd_files_match.group(1):
            violations.append(
                "mockUnbrickHandlers.ts: Fat16PlacedFileReport mock uses stale 'sector_count' instead of 'cluster_count'"
            )

    src_dir = root / "apps" / "desktop" / "src"
    if src_dir.is_dir():
        for ts_file in sorted(src_dir.rglob("*.ts*")):
            rel_ts = ts_file.relative_to(root).as_posix()
            text_ts = ts_file.read_text(encoding="utf-8", errors="ignore")
            if _BGO_TRAP_HEX_RE.search(text_ts):
                violations.append(
                    f"{rel_ts}: forbidden Spansion BGO geometry trap literal (0x801A0000/0x80470000; use 0x80130000..0x80400000)"
                )

    violations.extend(check_kotlin_bridge_and_guard_parity(root))
    return tuple(violations)
