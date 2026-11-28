//! Bounded JSON/text serializers and docs traversal helpers for MCP resources.

use anyhow::Result;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

/// Hard payload ceiling (`32 KiB`) for single-shot MCP `resources/read` responses to prevent token exhaustion.
pub const MAX_MCP_RESOURCE_BYTES: usize = 32 * 1024;

pub(crate) fn truncate_mcp_text_to_cap(text: &str, max_bytes: usize, uri: &str) -> String {
    if text.len() <= max_bytes {
        return text.to_string();
    }
    let notice = format!(
        "\n\n[TRUNCATED AT {} KiB ({} bytes total) for {} — do NOT dump huge logs/pseudocode via resources/read. Use `panadiga_search_code`, `panadiga_search_visuals`, or `panadiga_rag_query` for targeted retrieval.]\n",
        max_bytes / 1024,
        text.len(),
        uri
    );
    let keep_budget = max_bytes.saturating_sub(notice.len());
    let mut end = keep_budget.min(text.len());
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{}", &text[..end], notice)
}

pub(crate) fn json_resource_response(uri: &str, text: String) -> Value {
    json!({
        "contents": [{
            "uri": uri,
            "mimeType": "application/json",
            "text": text
        }]
    })
}

pub(crate) fn serialize_json_bounded(uri: &str, value: &Value, max_bytes: usize) -> Result<String> {
    let pretty = serde_json::to_string_pretty(value)?;
    if pretty.len() <= max_bytes {
        return Ok(pretty);
    }
    let compact = serde_json::to_string(value)?;
    if compact.len() <= max_bytes {
        return Ok(compact);
    }
    let envelope = json!({
        "uri": uri,
        "truncated": true,
        "original_bytes": compact.len(),
        "max_bytes": max_bytes,
        "note": format!(
            "Payload exceeded {} KiB budget for {uri}; query targeted MCP tools (`panadiga_ghidra_atlas`, `panadiga_symbol_lookup`, `panadiga_search_code`, `panadiga_rag_query`).",
            max_bytes / 1024
        )
    });
    Ok(serde_json::to_string(&envelope)?)
}

pub(crate) fn serialize_collection_bounded<T: serde::Serialize>(
    items: &[T],
    max_bytes: usize,
    build_value: impl Fn(&[T], bool) -> Value,
) -> Result<String> {
    let full = build_value(items, false);
    let pretty = serde_json::to_string_pretty(&full)?;
    if pretty.len() <= max_bytes {
        return Ok(pretty);
    }
    let compact = serde_json::to_string(&full)?;
    if compact.len() <= max_bytes {
        return Ok(compact);
    }
    let mut lo = 0usize;
    let mut hi = items.len();
    let mut best = serde_json::to_string(&build_value(&[], true))?;
    while lo < hi {
        let mid = lo + (hi - lo).div_ceil(2);
        let candidate = serde_json::to_string(&build_value(&items[..mid], true))?;
        if candidate.len() <= max_bytes {
            best = candidate;
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    Ok(best)
}

pub(crate) fn serialize_array_or_envelope_bounded<T: serde::Serialize>(
    uri: &str,
    items: &[T],
    max_bytes: usize,
) -> Result<String> {
    let pretty = serde_json::to_string_pretty(items)?;
    if pretty.len() <= max_bytes {
        return Ok(pretty);
    }
    let compact = serde_json::to_string(items)?;
    if compact.len() <= max_bytes {
        return Ok(compact);
    }
    serialize_collection_bounded(items, max_bytes, |slice, truncated| {
        json!({
            "uri": uri,
            "truncated": truncated,
            "total_items": items.len(),
            "returned_items": slice.len(),
            "items": slice
        })
    })
}

pub(crate) fn serialize_profile_bounded(
    uri: &str,
    resolved: &panadiga_core::ssot::ResolvedModelProfile,
    max_bytes: usize,
) -> Result<String> {
    let full_val = serde_json::to_value(resolved)?;
    let pretty = serde_json::to_string_pretty(&full_val)?;
    if pretty.len() <= max_bytes {
        return Ok(pretty);
    }
    let compact = serde_json::to_string(&full_val)?;
    if compact.len() <= max_bytes {
        return Ok(compact);
    }
    let mut summary = full_val.clone();
    if let Some(train_obj) = summary.get_mut("train").and_then(Value::as_object_mut)
        && let Some(builds) = train_obj.get("main_builds").and_then(Value::as_array)
    {
        let names: Vec<Value> = builds
            .iter()
            .filter_map(|b| b.get("slot_name").cloned())
            .collect();
        train_obj.insert("main_build_slots".to_string(), Value::Array(names));
        train_obj.remove("main_builds");
    }
    if let Some(obj) = summary.as_object_mut() {
        obj.insert("truncated".to_string(), json!(true));
        obj.insert(
            "note".to_string(),
            json!("Condensed train build arrays to remain valid JSON <= 32 KiB."),
        );
    }
    serialize_json_bounded(uri, &summary, max_bytes)
}

pub(crate) fn collect_markdown_docs(docs_dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(docs_dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();

    for p in paths {
        if p.is_dir() {
            collect_markdown_docs(&p, out);
        } else if p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("md") {
            out.push(p);
        }
    }
}
