"""Markdown rendering helpers for the Panadiga Ghidra Forensic Atlas."""

from __future__ import annotations

from collections.abc import Mapping

from scripts.panadiga_cli_bridge import JsonDict, JsonValue


def _dict_items(val: JsonValue) -> list[Mapping[str, object]]:
    return [x for x in val if isinstance(x, dict)] if isinstance(val, list) else []


def _str_list(val: object) -> list[str]:
    return [str(v) for v in val] if isinstance(val, list) else []


def render_atlas_markdown(atlas: JsonDict) -> str:
    """Render concise deterministic Markdown reference companion to the JSON forensic atlas."""
    s = atlas["summary"]
    assert isinstance(s, dict)
    sha = str(atlas["atlas_sha256"])
    hdrs = _dict_items(atlas["headers_and_footers"])
    hexs = _dict_items(atlas["hex_constants"])
    bws = _dict_items(atlas["bitwise_patterns"])
    funcs = _dict_items(atlas["functions"])

    lines: list[str] = [
        "# Panadiga 100%-Disassembled Ghidra Forensic Atlas Index",
        "",
        "> Gerado deterministicamente por `python scripts/generate_firmware_atlas.py --write`. "
        "Verifique deriva com `--check`.",
        f"> **Atlas Fingerprint (`SHA-256`):** `{sha}`",
        "> **JSON Completo:** `profiles/forensic_atlas/firmware_forensic_atlas.json`",
        "",
        "## 1. Cobertura Zero-Undef & Totais Indexados",
        "",
        "| Métrica | Valor |",
        "| :--- | ---: |",
        f"| Programas MN103S Zero-Undef | {s['mn103s_zero_undef_programs']} / {s['fleet_analyzed_programs']} |",
        f"| Instruções & Funções Frota Ghidra | {s['fleet_total_instructions']:,} insns · {s['fleet_total_functions']:,} funcs |",
        f"| Funções Curadas (`doc_*.txt`) | {s['doc_functions_indexed']} |",
        f"| Índices `profiles/symbols/` | {s['symbol_index_files']} |",
        f"| Constantes Hex / MMIO Catalogadas | {s['hex_constants_indexed']} |",
        f"| Padrões Bitwise Catalogados | {s['bitwise_patterns_indexed']} |",
        f"| Headers, Footers & Magics SSOT | {s['headers_and_footers_indexed']} |",
        f"| Armadilhas Catalogadas (`profiles/traps/`) | {s['traps_indexed']} |",
        "",
        "## 2. Headers, Footers, Magics & Fronteiras Físicas",
        "",
        "| Artefato | Tipo | Assinatura / Janela | Notas |",
        "| :--- | :--- | :--- | :--- |",
        *[f"| `{h['artifact']}` | `{h['kind']}` | `{h['signature']}` | {h['notes']} |" for h in hdrs],
        "",
        "## 3. Top Constantes Hexadecimais & Endereços MMIO/Flash",
        "",
        "| Hex | Barramento / Classe | Ocorrências | Sample VAs |",
        "| :--- | :--- | ---: | :--- |",
        *[
            f"| `{x['hex']}` | `{x['category']}` | {x['function_count']} | "
            + ", ".join(f"`{v}`" for v in _str_list(x.get("sample_vas"))[:4])
            + " |"
            for x in hexs[:40]
        ],
        "",
        "## 4. Top Máscaras & Operações Bitwise (`doc_*.txt`)",
        "",
        "| Padrão Bitwise | Funções | Sample VAs |",
        "| :--- | ---: | :--- |",
        *[
            f"| `{b['pattern']}` | {b['occurrence_count']} | "
            + ", ".join(f"`{v}`" for v in _str_list(b.get("sample_vas"))[:4])
            + " |"
            for b in bws[:30]
        ],
        "",
        "## 5. Funções & Callers Curados (`doc_*.txt` — Amostra Direta)",
        "",
        "| VA | Símbolo / Alias | Tamanho | Callers | Origem |",
        "| :--- | :--- | ---: | :--- | :--- |",
        *[
            f"| `{f['va']}` | `{f['alias']}` | {f['size_bytes']} B | "
            + (", ".join(f"`{c}`" for c in _str_list(f.get("callers"))[:4]) or "—")
            + f" | `{f['source_file']}` |"
            for f in funcs[:60]
        ],
        "",
    ]
    return "\n".join(lines)
