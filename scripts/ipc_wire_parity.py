"""Rust <-> TypeScript IPC wire contract and mock parity validation."""

from __future__ import annotations

from pathlib import Path
import re
from typing import Final

IPC_WIRE_CONTRACTS: Final[tuple[tuple[str, str, str, str], ...]] = (
    (
        "crates/panadiga-core/src/re/unbrick_sd_kit/fat16_builder/mod.rs",
        "Fat16PlacedFileReport",
        "apps/desktop/src/models/unbrick/sdCardCreator.ts",
        "Fat16PlacedFileReport",
    ),
    (
        "crates/panadiga-core/src/re/unbrick_sd_kit/creator/plan.rs",
        "SdTargetDriveInfo",
        "apps/desktop/src/models/unbrick/sdCardCreator.ts",
        "SdTargetDriveInfo",
    ),
    (
        "crates/panadiga-core/src/re/unbrick_sd_kit/compose/types.rs",
        "SdUnbrickKitReport",
        "apps/desktop/src/models/unbrick/sdInspectionAndKit.ts",
        "SdUnbrickKitReport",
    ),
    (
        "crates/panadiga-core/src/re/unbrick_sd_kit/verify/mod.rs",
        "SdMediaVerificationReport",
        "apps/desktop/src/models/unbrick/sdInspectionAndKit.ts",
        "SdMediaVerificationReport",
    ),
    (
        "crates/panadiga-core/src/re/unbrick_workbench/catalog.rs",
        "UnbrickWorkspaceReport",
        "apps/desktop/src/models/unbrick/sdInspectionAndKit.ts",
        "UnbrickWorkspaceReport",
    ),
    (
        "crates/panadiga-core/src/re/bgo_unbrick.rs",
        "Prog061BgoInspection",
        "apps/desktop/src/models/unbrick/passthroughAndBgo.ts",
        "Prog061BgoInspection",
    ),
    (
        "crates/panadiga-core/src/pico/log_decoder/mod.rs",
        "Am34BootLogReport",
        "apps/desktop/src/models/manuals.ts",
        "Am34BootLogReport",
    ),
    (
        "crates/panadiga-crypto/src/extrhead/types.rs",
        "ExtrheadHeader",
        "apps/desktop/src/models/crypto.ts",
        "ExtrheadHeader",
    ),
    (
        "crates/panadiga-core/src/pico/platforms/models.rs",
        "PicoDeviceInfo",
        "apps/desktop/src/models/pico.ts",
        "PicoDeviceInfo",
    ),
    (
        "apps/desktop/src-tauri/src/pico/types.rs",
        "PicoStatusResponse",
        "apps/desktop/src/models/pico.ts",
        "PicoStatusResponse",
    ),
    (
        "apps/desktop/src-tauri/src/pico/types.rs",
        "PicoDeviceStatusDto",
        "apps/desktop/src/models/pico.ts",
        "PicoDeviceStatus",
    ),
    (
        "apps/desktop/src-tauri/src/commands/unbrick_dto.rs",
        "SdUnbrickKitRequestDto",
        "apps/desktop/src/models/unbrick/sdInspectionAndKit.ts",
        "SdUnbrickKitRequestDto",
    ),
    (
        "apps/desktop/src-tauri/src/commands/frm_pack/paths.rs",
        "PackFrmRequestDto",
        "apps/desktop/src/models/crypto.ts",
        "PackFrmRequest",
    ),
    (
        "apps/desktop/src-tauri/src/commands/unbrick/sd_creator.rs",
        "FlashSdRecoveryCardRequestDto",
        "apps/desktop/src/models/unbrick/sdCardCreator.ts",
        "FlashSdRecoveryCardRequest",
    ),
    (
        "crates/panadiga-core/src/hdd/writer/composed_flash/mod.rs",
        "ComposedHddFlashReport",
        "apps/desktop/src/models/vault.ts",
        "ComposedHddFlashReport",
    ),
    (
        "crates/panadiga-core/src/hdd/writer/eh55_flash/types.rs",
        "Eh55HddFlashReport",
        "apps/desktop/src/models/hddFlashModels.ts",
        "Eh55HddFlashReport",
    ),
    (
        "apps/desktop/src-tauri/src/commands/ssot_studio.rs",
        "SsotStudioBundleDto",
        "apps/desktop/src/services/ssotStudioService.ts",
        "SsotStudioBundle",
    ),
    (
        "apps/desktop/src-tauri/src/commands/ssot_studio.rs",
        "SsotStudioValidationDto",
        "apps/desktop/src/services/ssotStudioService.ts",
        "SsotStudioValidationResult",
    ),
    (
        "apps/desktop/src-tauri/src/commands/ssot_studio.rs",
        "SsotStudioSaveResultDto",
        "apps/desktop/src/services/ssotStudioService.ts",
        "SsotStudioSaveResult",
    ),
    (
        "apps/desktop/src-tauri/src/commands/hardware_diag/davis_ide.rs",
        "PicoProbeDavisIdeRequestDto",
        "apps/desktop/src/models/davisProbe.ts",
        "PicoProbeDavisIdeRequest",
    ),
    (
        "apps/desktop/src-tauri/src/commands/hardware_diag/davis_ide.rs",
        "PicoProbeDavisIdeResponseDto",
        "apps/desktop/src/models/davisProbe.ts",
        "PicoProbeDavisIdeResponse",
    ),
    (
        "apps/desktop/src-tauri/src/commands/silicon_explorer.rs",
        "SiliconBarrierCheckDto",
        "apps/desktop/src/models/silicon.ts",
        "SiliconBarrierCheck",
    ),
)

_RUST_FIELD_RE: Final[re.Pattern[str]] = re.compile(r"pub\s+(\w+)\s*:\s*([^,]+)")
_SERDE_RENAME_RE: Final[re.Pattern[str]] = re.compile(r'rename\s*=\s*"([^"]+)"')
_TS_FIELD_RE: Final[re.Pattern[str]] = re.compile(r"(?:readonly\s+)?(\w+)(\??)\s*:")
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
    header_lines = source_text[: match.start()].splitlines()[-6:]
    struct_attrs: list[str] = []
    for raw in reversed(header_lines):
        stripped = raw.strip()
        if not stripped:
            break
        if stripped.startswith("#[") or stripped.startswith("//"):
            struct_attrs.append(stripped)
        else:
            break
    camel_case = any('rename_all = "camelCase"' in attr for attr in struct_attrs)
    depth = 1
    pos = match.end()
    start = pos
    while pos < len(source_text) and depth > 0:
        ch = source_text[pos]
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
        pos += 1
    if depth != 0:
        return None
    fields: set[str] = set()
    pending_attrs: list[str] = []
    for raw in source_text[start : pos - 1].splitlines():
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
