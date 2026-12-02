//! Input path resolution, read-only flash inspection, and shared CoW filesystem primitives.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail};

pub use panadiga_constants::forensic::resolve_input_path;

use super::super::pure::{NvramCleanReport, inspect_flash_nvram_slice};
use crate::constants::SPANSION_FLASH_SIZE_BYTES;

/// Reads a resolved flash binary file into a byte vector.
/// Shared by both `inspect_flash_nvram` (read-only) and `clean_flash_nvram` (read-write).
pub(super) fn read_flash_file(resolved_input: &Path) -> Result<Vec<u8>> {
    let mut flash_bytes = Vec::with_capacity(SPANSION_FLASH_SIZE_BYTES);
    let mut file = File::open(resolved_input)
        .with_context(|| format!("Failed to open flash binary: {}", resolved_input.display()))?;
    file.read_to_end(&mut flash_bytes)
        .with_context(|| "Failed reading flash binary content")?;
    Ok(flash_bytes)
}

fn normalize_cow_comparison_path(path: &Path) -> PathBuf {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    let mut lexical = PathBuf::new();
    for comp in abs.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                let _ = lexical.pop();
            }
            other => lexical.push(other.as_os_str()),
        }
    }
    if let Ok(canon) = fs::canonicalize(&lexical) {
        return canon;
    }
    let mut tail = Vec::new();
    let mut probe = lexical.as_path();
    while let Some(parent) = probe.parent() {
        if let Some(name) = probe.file_name() {
            tail.push(name.to_os_string());
        }
        if let Ok(canon_anc) = fs::canonicalize(parent) {
            let mut out = canon_anc;
            for seg in tail.into_iter().rev() {
                out.push(seg);
            }
            return out;
        }
        probe = parent;
    }
    lexical
}

/// Verifies that `candidate` does not refer to the same file on disk as `reference` (CoW invariant),
/// resolving symlinks and longest existing ancestors even when `candidate` does not yet exist.
pub fn ensure_distinct_cow_path(
    reference: &Path,
    candidate: &Path,
    role: &str,
    target_desc: &str,
) -> Result<()> {
    let norm_ref = normalize_cow_comparison_path(reference);
    let norm_cand = normalize_cow_comparison_path(candidate);
    let same_path = reference == candidate
        || if cfg!(windows) {
            norm_ref
                .to_string_lossy()
                .eq_ignore_ascii_case(&norm_cand.to_string_lossy())
        } else {
            norm_ref == norm_cand
        };
    if same_path {
        bail!(
            "[FORENSIC INVARIANT VIOLATION] {role} path ({}) cannot overwrite {target_desc} ({}) in-place.",
            candidate.display(),
            reference.display()
        );
    }
    Ok(())
}

pub(super) fn write_cow_file(path: &Path, bytes: &[u8], desc: &str) -> Result<()> {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(fs::create_dir_all)
        .transpose()?;
    fs::write(path, bytes).with_context(|| format!("Failed writing {desc} to {}", path.display()))
}

/// Inspects a flash dump in a 100% read-only manner without any disk-write side effects.
pub fn inspect_flash_nvram(input_path: &Path) -> Result<NvramCleanReport> {
    let resolved_input = resolve_input_path(input_path)?;
    let flash_bytes = read_flash_file(&resolved_input)?;

    inspect_flash_nvram_slice(&flash_bytes, &resolved_input.to_string_lossy())
}
