#![forbid(unsafe_code)]

//! WORM read-only permission enforcement, bucket extension validation, checksum manifests,
//! and embedded NOR `EXTRHEAD "DRV "` extractor for the forensic session vault.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use panadiga_vault::{Journal, JournalActor, JournalVerificationReport};

use crate::crypto::{ExtrheadCryptMode, unpack_extrhead};

use super::layout::ingest_vault_artifact_with_actor;
use super::wal::ensure_not_symlink;
use super::{VaultArtifactRecord, VaultBucket};

const NOR_DRV_SEARCH_BASE: usize = 0x08_0000;
const NOR_DRV_SEARCH_END: usize = 0x20_0000;
#[cfg(unix)]
const UNIX_WORM_FILE_MODE: u32 = 0o444;
#[cfg(unix)]
const UNIX_MUTABLE_FILE_MODE: u32 = 0o644;
#[cfg(unix)]
const UNIX_MUTABLE_DIR_MODE: u32 = 0o755;

pub(super) fn apply_immutable_readonly(path: &Path) -> Result<()> {
    let mut perms = fs::metadata(path)
        .with_context(|| format!("Reading metadata for {}", path.display()))?
        .permissions();
    #[cfg(not(unix))]
    perms.set_readonly(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        perms.set_mode(UNIX_WORM_FILE_MODE);
    }
    fs::set_permissions(path, perms)
        .with_context(|| format!("Setting WORM read-only permissions on {}", path.display()))
}

fn clear_readonly_recursive(path: &Path) -> std::io::Result<()> {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return Ok(());
    };
    if meta.is_dir() {
        for entry in fs::read_dir(path)? {
            clear_readonly_recursive(&entry?.path())?;
        }
    }
    if !meta.file_type().is_symlink() {
        let mut perms = meta.permissions();
        if perms.readonly() {
            #[cfg(not(unix))]
            #[allow(clippy::permissions_set_readonly_false)]
            perms.set_readonly(false);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                perms.set_mode(if meta.is_dir() {
                    UNIX_MUTABLE_DIR_MODE
                } else {
                    UNIX_MUTABLE_FILE_MODE
                });
            }
            fs::set_permissions(path, perms)?;
        }
    }
    Ok(())
}

/// Recursively clears WORM read-only permissions before removing a temporary vault tree.
pub fn remove_dir_all_readonly_safe(root: &Path) -> std::io::Result<()> {
    if !root.exists() {
        return Ok(());
    }
    clear_readonly_recursive(root)?;
    fs::remove_dir_all(root)
}

/// Verifies `<session_dir>/journal/ops.jsonl` chain integrity under a shared advisory lock.
pub fn verify_vault_session_journal(session_dir: &Path) -> Result<JournalVerificationReport> {
    Journal::verify_readonly(session_dir)
        .with_context(|| format!("Verifying vault journal at {}", session_dir.display()))
}

/// Returns `<session_dir>/<bucket>` and ensures the bucket directory exists (non-symlink).
pub fn session_bucket_dir(session_dir: &Path, bucket: VaultBucket) -> Result<PathBuf> {
    ensure_not_symlink(session_dir, "session directory")?;
    let dir = session_dir.join(bucket.dir_name());
    ensure_not_symlink(&dir, "bucket directory")?;
    fs::create_dir_all(&dir)
        .with_context(|| format!("Creating vault bucket directory {}", dir.display()))?;
    ensure_not_symlink(&dir, "bucket directory")?;
    Ok(dir)
}

pub(super) fn validate_bucket_extension(filename: &str, bucket: VaultBucket) -> Result<()> {
    let ext = Path::new(filename)
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match bucket {
        VaultBucket::Raw => {
            if ext == "frm" {
                bail!(
                    "Vault segregation violation: .FRM file '{filename}' belongs in frm/, NEVER raw/"
                );
            }
            if !matches!(ext.as_str(), "bin" | "img" | "nvram" | "dump") {
                bail!("Vault raw/ accepts .bin, .img, .nvram, or .dump (got '{filename}')");
            }
        }
        VaultBucket::Frm => {
            if ext != "frm" {
                bail!(
                    "Vault segregation violation: frm/ accepts ONLY .FRM files (got '{filename}')"
                );
            }
        }
        VaultBucket::Recompiled => {}
    }
    Ok(())
}

pub(super) fn rewrite_bucket_sums_manifest(
    session_dir: &Path,
    bucket: VaultBucket,
    records: &[VaultArtifactRecord],
) -> Result<()> {
    let mut text = String::new();
    for rec in records {
        text.push_str(&format!(
            "{}  {}/{}\n",
            rec.sha256,
            bucket.dir_name(),
            rec.filename
        ));
    }
    let path = session_dir.join(bucket.sums_filename());
    super::wal::write_bytes_atomic(&path, text.as_bytes(), "vault checksum manifest")
}

/// Scans an 8 MiB NOR capture for an embedded `EXTRHEAD "DRV "` container (plaintext or Feistel-wrapped)
/// and archives it into `raw/drv_from_nor.bin`, recording the explicit caller `actor`.
pub fn extract_nor_drv_into_vault_with_actor(
    session_dir: &Path,
    nor_bytes: &[u8],
    actor: JournalActor,
) -> Result<VaultArtifactRecord> {
    let limit = nor_bytes.len().min(NOR_DRV_SEARCH_END);
    if limit <= NOR_DRV_SEARCH_BASE + 64 {
        bail!(
            "NOR image too small ({} B) to scan for embedded DRV container",
            nor_bytes.len()
        );
    }
    let mut off = NOR_DRV_SEARCH_BASE;
    while off + 0x48 <= limit {
        let head = &nor_bytes[off..off + 8];
        if !head.iter().all(|&b| b == 0xFF) {
            let mode = if head == b"EXTRHEAD" {
                ExtrheadCryptMode::Plain
            } else {
                ExtrheadCryptMode::Drv
            };
            let slice = &nor_bytes[off..limit];
            if let Ok(unpacked) = unpack_extrhead(slice, mode)
                && unpacked.header.tag.trim().eq_ignore_ascii_case("DRV")
                && unpacked.checksum_valid
            {
                let footer_span = if unpacked.header.footer_offset >= 0x40 {
                    unpacked.header.footer_offset as usize + 8
                } else {
                    0x40 + unpacked.header.src_len as usize + 8
                };
                let total_len = ((footer_span + 7) & !7).min(slice.len());
                return ingest_vault_artifact_with_actor(
                    session_dir,
                    &slice[..total_len],
                    "drv_from_nor.bin",
                    VaultBucket::Raw,
                    &format!("extracted_nor@0x{off:06X}"),
                    None,
                    actor,
                );
            }
        }
        off += 0x1000;
    }
    bail!("No EXTRHEAD DRV container found inside NOR 0x080000..0x200000")
}

/// Scans an 8 MiB NOR capture for an embedded `EXTRHEAD "DRV "` container and archives it as `JournalActor::Cli`.
pub fn extract_nor_drv_into_vault(
    session_dir: &Path,
    nor_bytes: &[u8],
) -> Result<VaultArtifactRecord> {
    extract_nor_drv_into_vault_with_actor(session_dir, nor_bytes, JournalActor::Cli)
}
