"""Production Rust zero-unwrap, zero-expect, zero-panic, and incomplete-macro gates."""

from __future__ import annotations

from collections.abc import Callable, Iterator, Mapping
from dataclasses import dataclass
from pathlib import Path
import re
from types import MappingProxyType
from typing import Final

# Per-file hard caps (strictly non-increasing ratchet toward zero) for SSOT compile-time generators.
PROD_PANIC_MACRO_ALLOWLIST: Final[Mapping[str, int]] = MappingProxyType(
    {
        "crates/panadiga-core/src/ssot/pico_header/tables_gen.rs": 6,
        "crates/panadiga-core/src/ssot/spec/commands.rs": 3,
        "crates/panadiga-core/src/ssot/spec/hardware.rs": 3,
    }
)

PROD_EXPECT_ALLOWLIST: Final[Mapping[str, int]] = MappingProxyType(
    {
        "apps/desktop/src-tauri/src/lib.rs": 1,
        "crates/panadiga-core/src/re/error_dict/mod.rs": 1,
        "crates/panadiga-core/src/ssot/digaos_header/device_catalog_render.rs": 1,
        "crates/panadiga-core/src/ssot/digaos_header/header_gen.rs": 3,
        "crates/panadiga-core/src/ssot/digaos_header/header_sections.rs": 5,
        "crates/panadiga-core/src/ssot/digaos_header/mod.rs": 2,
        "crates/panadiga-core/src/ssot/digaos_header/tables_ts_gen.rs": 1,
        "crates/panadiga-core/src/ssot/pico_header/header_gen.rs": 11,
        "crates/panadiga-core/src/ssot/pico_header/spec_tables.rs": 1,
        "crates/panadiga-core/src/ssot/pico_header/tables_gen.rs": 10,
        "crates/panadiga-core/src/ssot/registry/mod.rs": 1,
        "crates/panadiga-core/src/ssot/spec/catalog.rs": 2,
        "crates/panadiga-core/src/ssot/ts_codegen/mod.rs": 1,
        "crates/panadiga-ir/src/macros.rs": 1,
        "crates/panadiga-profiles/src/schema.rs": 2,
    }
)

_CFG_TEST_RE: Final[re.Pattern[str]] = re.compile(r"#\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]")
_CHAR_LIT_RE: Final[re.Pattern[str]] = re.compile(
    r"'(?:[^'\\\r\n]|\\(?:.|x[0-9A-Fa-f]{2}|u\{[0-9A-Fa-f_]+\}))'"
)
_RAW_STR_START_RE: Final[re.Pattern[str]] = re.compile(r'(?:b|c)?r(#*)"')
_UNWRAP_RE: Final[re.Pattern[str]] = re.compile(r"\.unwrap\s*\(")
_EXPECT_RE: Final[re.Pattern[str]] = re.compile(r"\.expect\s*\(")
_PANIC_MACRO_RE: Final[re.Pattern[str]] = re.compile(
    r"\b(?:pan" + r"ic!|to" + r"do!|unimplem" + r"ented!|unreach" + r"able!)\s*\("
)
_TODO_UNIMPL_RE: Final[re.Pattern[str]] = re.compile(
    r"\b(?:to" + r"do!|unimplem" + r"ented!)\s*\("
)


@dataclass(frozen=True)
class _RustScanState:
    block_comment_depth: int = 0
    in_string: bool = False
    raw_hashes: int | None = None
    waiting_test_item: bool = False
    test_paren_depth: int = 0
    test_brace_depth: int = 0


def _strip_rust_comments_and_literals(
    raw_line: str,
    block_depth: int,
    in_string: bool,
    raw_hashes: int | None,
) -> tuple[str, int, bool, int | None]:
    out: list[str] = []
    i = 0
    n = len(raw_line)
    while i < n:
        if block_depth > 0:
            if raw_line[i : i + 2] == "/*":
                block_depth += 1
                i += 2
            elif raw_line[i : i + 2] == "*/":
                block_depth -= 1
                i += 2
            else:
                i += 1
            continue
        if raw_hashes is not None:
            end_marker = '"' + ("#" * raw_hashes)
            if raw_line.startswith(end_marker, i):
                out.append(" ")
                raw_hashes = None
                i += len(end_marker)
            else:
                i += 1
            continue
        if in_string:
            if raw_line[i] == "\\":
                i += 2
            elif raw_line[i] == '"':
                out.append(" ")
                in_string = False
                i += 1
            else:
                i += 1
            continue

        if raw_line[i : i + 2] == "//":
            break
        if raw_line[i : i + 2] == "/*":
            block_depth = 1
            i += 2
            continue
        if raw_line[i] == "'":
            char_m = _CHAR_LIT_RE.match(raw_line, i)
            if char_m is not None:
                out.append(" ")
                i = char_m.end()
                continue
        if i == 0 or not (raw_line[i - 1].isalnum() or raw_line[i - 1] == "_"):
            raw_m = _RAW_STR_START_RE.match(raw_line, i)
            if raw_m is not None:
                raw_hashes = len(raw_m.group(1))
                i = raw_m.end()
                continue
        if raw_line[i] == '"':
            out.append(" ")
            in_string = True
            i += 1
            continue
        out.append(raw_line[i])
        i += 1

    return "".join(out), block_depth, in_string, raw_hashes


def _filter_cfg_test_items(code_line: str, state: _RustScanState) -> tuple[str, _RustScanState]:
    kept: list[str] = []
    waiting = state.waiting_test_item
    paren_depth = state.test_paren_depth
    brace_depth = state.test_brace_depth
    i = 0
    n = len(code_line)

    while i < n:
        if brace_depth > 0:
            ch = code_line[i]
            if ch == "{":
                brace_depth += 1
            elif ch == "}":
                brace_depth -= 1
            i += 1
            continue
        if waiting:
            ch = code_line[i]
            if ch == "(":
                paren_depth += 1
            elif ch == ")":
                paren_depth = max(0, paren_depth - 1)
            elif ch == "{" and paren_depth == 0:
                brace_depth = 1
                waiting = False
            elif ch == ";" and paren_depth == 0:
                waiting = False
            i += 1
            continue

        cfg_m = _CFG_TEST_RE.search(code_line, i)
        if cfg_m is None:
            kept.append(code_line[i:])
            break
        if cfg_m.start() > i:
            kept.append(code_line[i : cfg_m.start()])
        waiting = True
        paren_depth = 0
        i = cfg_m.end()

    next_state = _RustScanState(
        block_comment_depth=state.block_comment_depth,
        in_string=state.in_string,
        raw_hashes=state.raw_hashes,
        waiting_test_item=waiting,
        test_paren_depth=paren_depth,
        test_brace_depth=brace_depth,
    )
    return "".join(kept), next_state


def _iter_rust_file_prod_lines(root: Path, path: Path) -> Iterator[tuple[str, int, str]]:
    rel = path.relative_to(root).as_posix()
    lines = path.read_text(encoding="utf-8", errors="ignore").splitlines()
    state = _RustScanState()
    for line_no, raw_line in enumerate(lines, 1):
        stripped, block_d, in_str, raw_h = _strip_rust_comments_and_literals(
            raw_line,
            state.block_comment_depth,
            state.in_string,
            state.raw_hashes,
        )
        prod_code, state = _filter_cfg_test_items(
            stripped,
            _RustScanState(
                block_comment_depth=block_d,
                in_string=in_str,
                raw_hashes=raw_h,
                waiting_test_item=state.waiting_test_item,
                test_paren_depth=state.test_paren_depth,
                test_brace_depth=state.test_brace_depth,
            ),
        )
        if prod_code.strip():
            yield rel, line_no, prod_code


def _iter_prod_rust_code_lines(root: Path) -> Iterator[tuple[str, int, str]]:
    search_roots = [*sorted((root / "crates").glob("*/src")), root / "apps" / "desktop" / "src-tauri" / "src"]
    rs_files = sorted(p for base in search_roots if base.is_dir() for p in base.rglob("*.rs"))
    for path in rs_files:
        rel = path.relative_to(root).as_posix()
        if "/tests/" in rel or path.name.endswith("tests.rs") or path.name.startswith("test_"):
            continue
        yield from _iter_rust_file_prod_lines(root, path)


def _scan_prod_rust(
    root: Path,
    matcher: Callable[[str], bool],
    label: str,
    allowlist_caps: Mapping[str, int] | None = None,
) -> tuple[str, ...]:
    hits: list[str] = []
    per_file_counts: dict[str, int] = {}
    for rel, line_no, code in _iter_prod_rust_code_lines(root):
        if not matcher(code):
            continue
        cap = 0 if allowlist_caps is None else allowlist_caps.get(rel, 0)
        if cap == 0:
            hits.append(f"{rel}:{line_no}: {label}: {code.strip()}")
            continue
        next_count = per_file_counts.get(rel, 0) + 1
        per_file_counts[rel] = next_count
        if next_count > cap:
            hits.append(f"{rel}:{line_no}: {label} (exceeds cap {cap}): {code.strip()}")
    return tuple(hits)


def check_prod_rust_zero_unwrap(root: Path) -> tuple[str, ...]:
    """Fail if any production Rust source outside tests contains `.unwrap()`."""
    return _scan_prod_rust(root, lambda code: _UNWRAP_RE.search(code) is not None, "forbidden .unwrap()")


def check_prod_rust_zero_expect(root: Path) -> tuple[str, ...]:
    """Fail if production Rust code exceeds strict SSOT/schema/CLI bootstrap `.expect()` caps."""
    return _scan_prod_rust(
        root,
        lambda code: _EXPECT_RE.search(code) is not None,
        "forbidden .expect()",
        allowlist_caps=PROD_EXPECT_ALLOWLIST,
    )


def check_prod_rust_zero_panic_macros(root: Path) -> tuple[str, ...]:
    """Fail if production Rust code exceeds strict SSOT compile-time panic macro caps."""
    return _scan_prod_rust(
        root,
        lambda code: _PANIC_MACRO_RE.search(code) is not None,
        "forbidden panic/todo/unimplemented macro",
        allowlist_caps=PROD_PANIC_MACRO_ALLOWLIST,
    )


def check_prod_rust_zero_todo_unimplemented(root: Path) -> tuple[str, ...]:
    """Fail with zero allowlist if any production Rust file or build.rs contains incomplete stubs."""
    build_files = [
        p
        for p in (*sorted((root / "crates").glob("*/build.rs")), root / "apps" / "desktop" / "src-tauri" / "build.rs")
        if p.is_file()
    ]
    hits: list[str] = [
        f"{rel}:{line_no}: forbidden incomplete macro (zero allowlist): {code.strip()}"
        for rel, line_no, code in _iter_prod_rust_code_lines(root)
        if _TODO_UNIMPL_RE.search(code) is not None
    ]
    for build_path in build_files:
        for rel, line_no, code in _iter_rust_file_prod_lines(root, build_path):
            if _TODO_UNIMPL_RE.search(code) is not None:
                hits.append(f"{rel}:{line_no}: forbidden incomplete macro in build.rs: {code.strip()}")
    return tuple(hits)
