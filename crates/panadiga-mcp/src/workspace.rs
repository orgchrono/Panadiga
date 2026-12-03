//! Workspace root-jail confinement and forensic input helpers shared across MCP handlers.

use anyhow::{Context, Result, bail};
pub use panadiga_core::constants::resolve_workspace_root;
use serde_json::Value;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Maximum file payload (`128 MiB`) read into memory by MCP forensic/RE tools.
pub const MAX_MCP_TOOL_FILE_BYTES: usize = 128 * 1024 * 1024;

static MCP_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

const WINDOWS_RESERVED_STEMS: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

fn validate_mcp_path_segments(trimmed: &str) -> Result<()> {
    if trimmed.starts_with("\\\\")
        || trimmed.starts_with("//")
        || trimmed.starts_with("/\\")
        || trimmed.starts_with("\\/")
        || trimmed.starts_with('\\')
    {
        bail!("Path containment violation: UNC or rooted backslash path '{trimmed}' is forbidden");
    }
    let after_drive = if trimmed.len() >= 2
        && trimmed.as_bytes()[0].is_ascii_alphabetic()
        && trimmed.as_bytes()[1] == b':'
        && Path::new(trimmed).is_absolute()
    {
        #[cfg(not(windows))]
        bail!("Path containment violation: Windows drive-prefixed path '{trimmed}' is forbidden");
        #[cfg(windows)]
        &trimmed[2..]
    } else {
        trimmed
    };
    if after_drive.contains(':') {
        bail!("Path containment violation: ':' / NTFS ADS stream is forbidden in '{trimmed}'");
    }
    for segment in after_drive.split(['/', '\\']) {
        if segment == ".." {
            bail!("Path containment violation: '..' traversal is forbidden in '{trimmed}'");
        }
        let stem = segment
            .split('.')
            .next()
            .unwrap_or(segment)
            .trim_end_matches([' ', '.'])
            .trim_start();
        if !stem.is_empty()
            && WINDOWS_RESERVED_STEMS
                .iter()
                .any(|res| res.eq_ignore_ascii_case(stem))
        {
            bail!(
                "Path containment violation: reserved Windows device name '{segment}' in '{trimmed}'"
            );
        }
    }
    Ok(())
}

/// Resolves `raw` strictly inside canonicalized `root`, blocking traversal, NULs, ADS, DOS devices, and symlink escapes.
pub fn resolve_workspace_path(root: &Path, raw: &str) -> Result<PathBuf> {
    if raw.contains('\0') {
        bail!("Path containment violation: embedded NUL byte is forbidden");
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        bail!("Path containment violation: empty path is forbidden");
    }
    validate_mcp_path_segments(trimmed)?;

    let candidate = Path::new(trimmed);
    if candidate
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        bail!("Path containment violation: '..' traversal is forbidden in '{trimmed}'");
    }

    let canon_root = fs::canonicalize(root)
        .with_context(|| format!("Invalid MCP workspace root '{}'", root.display()))?;

    let joined = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        if candidate
            .components()
            .any(|c| matches!(c, Component::Prefix(_) | Component::RootDir))
        {
            bail!(
                "Path containment violation: rooted or drive-relative path '{trimmed}' is forbidden"
            );
        }
        canon_root.join(candidate)
    };

    canonicalize_within(&canon_root, &joined, trimmed)
}

/// Validates a path already derived inside `root` (stripping canonical `\\?\` prefix safely before jail validation).
pub fn resolve_workspace_derived_path(root: &Path, derived: &Path) -> Result<PathBuf> {
    let canon_root = fs::canonicalize(root)
        .with_context(|| format!("Invalid MCP workspace root '{}'", root.display()))?;
    if let Ok(rel) = derived.strip_prefix(&canon_root) {
        let rel_str = rel.to_string_lossy();
        if !rel_str.trim().is_empty() {
            return resolve_workspace_path(root, &rel_str);
        }
    }
    resolve_workspace_path(root, &derived.to_string_lossy())
}

fn canonicalize_within(canon_root: &Path, target: &Path, raw_label: &str) -> Result<PathBuf> {
    let mut cur = target.to_path_buf();
    let mut tail_segments: Vec<OsString> = Vec::new();

    while !cur.exists() {
        if cur.symlink_metadata().is_ok() {
            bail!("Path containment violation: dangling symlink is not permitted at '{raw_label}'");
        }
        let Some(name) = cur.file_name().map(|n| n.to_os_string()) else {
            bail!("Path containment violation: '{raw_label}' has no ancestor inside workspace");
        };
        tail_segments.push(name);
        let Some(parent) = cur.parent() else {
            bail!("Path containment violation: '{raw_label}' escapes workspace root");
        };
        cur = parent.to_path_buf();
    }

    let canon_existing = fs::canonicalize(&cur)
        .with_context(|| format!("Canonicalizing workspace path '{raw_label}'"))?;
    if !canon_existing.starts_with(canon_root) {
        bail!(
            "Path containment violation: '{raw_label}' resolves outside workspace root '{}'",
            canon_root.display()
        );
    }

    Ok(tail_segments
        .into_iter()
        .rev()
        .fold(canon_existing, |acc, seg| acc.join(seg)))
}

/// Reads a regular file into memory strictly bounded by `max_bytes` (prevents multi-GiB OOM).
pub fn read_bounded_file(path: &Path, max_bytes: usize) -> Result<Vec<u8>> {
    let meta = fs::metadata(path).with_context(|| format!("Reading '{}'", path.display()))?;
    if !meta.is_file() {
        bail!("MCP input path is not a regular file: '{}'", path.display());
    }
    if meta.len() > max_bytes as u64 {
        bail!(
            "File '{}' ({} bytes) exceeds MCP safety limit ({} bytes)",
            path.display(),
            meta.len(),
            max_bytes
        );
    }
    let file = File::open(path).with_context(|| format!("Opening '{}'", path.display()))?;
    let mut buf = Vec::with_capacity((meta.len() as usize).min(max_bytes));
    file.take((max_bytes as u64).saturating_add(1))
        .read_to_end(&mut buf)?;
    if buf.len() > max_bytes {
        bail!(
            "File '{}' exceeded MCP safety limit ({} bytes) during bounded read",
            path.display(),
            max_bytes
        );
    }
    Ok(buf)
}

/// Ensures parent directories exist and atomically writes a Copy-on-Write output artifact cleanly.
pub fn write_cow_artifact(out_path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = out_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let parent = out_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let stem = out_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("mcp_artifact");
    let seq = MCP_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".{stem}.mcp_tmp.{}.{seq}", std::process::id()));
    let write_res = (|| -> Result<()> {
        let mut f = File::create(&tmp_path)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    if let Err(err) = fs::rename(&tmp_path, out_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err.into());
    }
    Ok(())
}

/// Returns `workspace_root` when it contains `marker_dir`, climbing ancestors only when `workspace_root == "."`.
pub fn resolve_effective_workspace_for(workspace_root: &Path, marker_dir: &str) -> PathBuf {
    if workspace_root.join(marker_dir).is_dir() {
        return workspace_root.to_path_buf();
    }
    if workspace_root == Path::new(".") {
        if let Ok(canon) = fs::canonicalize(workspace_root) {
            for ancestor in canon.ancestors() {
                if ancestor.join(marker_dir).is_dir() {
                    return ancestor.to_path_buf();
                }
            }
        }
        return resolve_workspace_root();
    }
    workspace_root.to_path_buf()
}

/// Resolves the read-only `profiles/` catalog directory, allowing nested workspace crates
/// (directories containing `Cargo.toml`) to locate the parent workspace's `profiles/`
/// without allowing arbitrary sandboxed directories to escape upward.
pub fn resolve_profiles_catalog_root(workspace_root: &Path) -> PathBuf {
    if workspace_root.join("profiles").is_dir() {
        return workspace_root.to_path_buf();
    }
    if workspace_root == Path::new(".") {
        return resolve_effective_workspace_for(workspace_root, "profiles");
    }
    if workspace_root.join("Cargo.toml").is_file()
        && let Ok(canon) = fs::canonicalize(workspace_root)
    {
        for ancestor in canon.ancestors().skip(1).take(3) {
            if ancestor.join("Cargo.toml").is_file() && ancestor.join("profiles").is_dir() {
                return ancestor.to_path_buf();
            }
        }
    }
    workspace_root.to_path_buf()
}

fn canonicalize_maybe_missing(p: &Path) -> Option<PathBuf> {
    if let Ok(c) = fs::canonicalize(p) {
        return Some(c);
    }
    let parent = p.parent()?;
    let name = p.file_name()?;
    let cp = fs::canonicalize(parent).ok()?;
    Some(cp.join(name))
}

pub fn paths_refer_to_same_file(a: &Path, b: &Path) -> bool {
    let resolved_a = canonicalize_maybe_missing(a).unwrap_or_else(|| a.to_path_buf());
    let resolved_b = canonicalize_maybe_missing(b).unwrap_or_else(|| b.to_path_buf());
    if cfg!(windows) {
        resolved_a
            .to_string_lossy()
            .eq_ignore_ascii_case(&resolved_b.to_string_lossy())
    } else {
        resolved_a == resolved_b
    }
}

pub fn parse_u64_hex_or_dec(raw: &str) -> std::result::Result<u64, String> {
    let s = raw.trim();
    if let Some(hex_body) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u64::from_str_radix(hex_body, 16)
            .map_err(|_| format!("Invalid hexadecimal value format: {}", raw))
    } else {
        s.parse::<u64>()
            .map_err(|_| format!("Invalid integer/hex format: {}", raw))
    }
}

pub fn require_non_empty_str<'a>(args: &'a Value, key: &str) -> Result<&'a str> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("Missing required argument: {}", key))
}

pub fn optional_non_empty_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}
