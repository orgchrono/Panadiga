#![forbid(unsafe_code)]

//! Safe vault segment guards, symlink rejection, and write-ahead `Journal` helpers.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use panadiga_bench::stream::OpKind;
use panadiga_vault::{Journal, JournalActor, OpBeginParams, OpOutcome};

pub fn epoch_millis_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

fn is_windows_reserved_device_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches([' ', '.']);
    matches!(
        stem.to_ascii_uppercase().as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

pub fn ensure_not_symlink(path: &Path, role: &str) -> Result<()> {
    if let Ok(meta) = fs::symlink_metadata(path)
        && meta.file_type().is_symlink()
    {
        bail!(
            "SECURITY VIOLATION: Vault {role} '{}' cannot be a symbolic link",
            path.display()
        );
    }
    Ok(())
}

/// Atomically writes `bytes` to `path` via sibling temp file, `sync_all`, rename, and parent dir sync.
pub(crate) fn write_bytes_atomic(path: &Path, bytes: &[u8], role: &str) -> Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static ATOMIC_WRITE_SEQ: AtomicU64 = AtomicU64::new(0);

    ensure_not_symlink(path, role)?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let seq = ATOMIC_WRITE_SEQ.fetch_add(1, Ordering::Relaxed);
    let fname = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("artifact");
    let tmp_path = parent.join(format!(".{fname}.{}.{}.tmp", std::process::id(), seq));
    {
        let mut tmp_file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&tmp_path)
            .with_context(|| format!("Opening temp {role} {}", tmp_path.display()))?;
        tmp_file
            .write_all(bytes)
            .with_context(|| format!("Writing temp {role} {}", tmp_path.display()))?;
        tmp_file
            .sync_all()
            .with_context(|| format!("Syncing temp {role} {}", tmp_path.display()))?;
    }
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err).with_context(|| format!("Atomically replacing {role} {}", path.display()));
    }
    let _ = super::lock::sync_parent_dir(path);
    Ok(())
}

/// Rejects path separators, control chars (`\r`/`\n`/`\0`), DOS device names, or `..` traversal.
pub fn validate_safe_segment(raw: &str, label: &str) -> Result<String> {
    if raw.chars().any(char::is_control) {
        bail!("Invalid {label}: control characters are forbidden in vault segments");
    }
    let clean = raw.trim();
    if clean.is_empty()
        || clean == "."
        || clean == ".."
        || clean.contains(['/', '\\', ':', '\0'])
        || clean.contains("..")
        || is_windows_reserved_device_name(clean)
    {
        bail!("Invalid {label} '{raw}': must be a single clean non-reserved filename/id segment");
    }
    Ok(clean.to_string())
}

pub struct VaultWalSession {
    journal: Journal,
    op_id: String,
    contract_hash: String,
    started_ms: u64,
}

impl VaultWalSession {
    pub fn begin(
        session_dir: &Path,
        actor: JournalActor,
        op_kind: OpKind,
        target: &str,
        sha256: &str,
        meta: BTreeMap<String, String>,
    ) -> Result<Self> {
        let now_ms = epoch_millis_now();
        let short_sha = &sha256[..sha256.len().min(12)];
        let op_id = format!("{op_kind}_{now_ms}_{short_sha}");
        let contract_hash = format!("{:08X}", crate::ssot::pico_header::compute_pico_ssot_hash());
        let mut journal = Journal::open(session_dir, actor, now_ms)
            .with_context(|| format!("Opening vault journal at {}", session_dir.display()))?;
        journal.append_op_begin(OpBeginParams {
            op_id: op_id.clone(),
            contract_hash: contract_hash.clone(),
            op_kind,
            target: target.to_string(),
            input_sha256: Some(sha256.to_string()),
            nonce_id: None,
            vdd_mv: None,
            nsw5v_high: None,
            meta,
            ts_ms: now_ms,
        })?;
        Ok(Self {
            journal,
            op_id,
            contract_hash,
            started_ms: now_ms,
        })
    }

    pub fn commit_ok(mut self, target: &str, sha256: &str) -> Result<u64> {
        let now_ms = epoch_millis_now();
        let duration_ms = now_ms.saturating_sub(self.started_ms);
        self.journal
            .append_op_end(
                &self.op_id,
                &self.contract_hash,
                OpOutcome::Ok,
                duration_ms,
                Some(sha256.to_string()),
                None,
                Some(format!("archived {target}")),
                now_ms,
            )
            .context("Closing vault journal operation")
    }

    pub fn abort_err(mut self, detail: &str) {
        let now_ms = epoch_millis_now();
        let duration_ms = now_ms.saturating_sub(self.started_ms);
        let _ = self.journal.append_op_end(
            &self.op_id,
            &self.contract_hash,
            OpOutcome::Err,
            duration_ms,
            None,
            Some("VAULT_INGEST_FAILED".to_string()),
            Some(detail.to_string()),
            now_ms,
        );
    }
}
