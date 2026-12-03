#![forbid(unsafe_code)]

//! Fail-closed MCP execution policy: read-only defaults, HITL gating for live hardware,
//! UTF-8 safe output truncation, and append-only JSONL forensic audit logging.

use anyhow::{Result, bail};
use panadiga_core::nvram::calculate_hashes;
use serde_json::{Value, json};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// Maximum serialized tool payload size emitted over JSON-RPC stdio (64 KiB).
pub const DEFAULT_MCP_MAX_OUTPUT_BYTES: usize = 65_536;

/// Environment variable providing the Human-In-The-Loop authorization token for live bench tools.
pub const ENV_MCP_HITL_TOKEN: &str = "PANADIGA_MCP_HITL_TOKEN";

/// Environment variable specifying an optional JSONL audit log path when CLI `--audit-log` is unset.
pub const ENV_MCP_AUDIT_LOG: &str = "PANADIGA_MCP_AUDIT_LOG";

const TRUNCATION_NOTICE: &str = "\n... [MCP OUTPUT TRUNCATED AT 64 KiB LIMIT]";

/// Declarative fail-closed capability policy governing MCP tool execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpSecurityPolicy {
    pub allow_file_write: bool,
    pub allow_hardware_write: bool,
    pub hitl_token: Option<String>,
    pub max_output_bytes: usize,
    pub audit_log_path: Option<PathBuf>,
}

impl Default for McpSecurityPolicy {
    fn default() -> Self {
        Self::read_only()
    }
}

impl McpSecurityPolicy {
    /// Strict read-only baseline policy: rejects all filesystem writes and live hardware access.
    #[must_use]
    pub const fn read_only() -> Self {
        Self {
            allow_file_write: false,
            allow_hardware_write: false,
            hitl_token: None,
            max_output_bytes: DEFAULT_MCP_MAX_OUTPUT_BYTES,
            audit_log_path: None,
        }
    }

    /// Constructs runtime server policy from explicit operator CLI flags and environment variables.
    #[must_use]
    pub fn from_cli_and_env(
        allow_file_write: bool,
        allow_hardware_write: bool,
        cli_audit_log: Option<&Path>,
        workspace_root: &Path,
    ) -> Self {
        let hitl_token = std::env::var(ENV_MCP_HITL_TOKEN)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let env_audit = std::env::var_os(ENV_MCP_AUDIT_LOG).and_then(|raw| {
            let trimmed = raw.to_string_lossy().trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(PathBuf::from(trimmed))
            }
        });

        let audit_log_path = cli_audit_log.map(Path::to_path_buf).or(env_audit).map(|p| {
            if p.is_absolute() {
                p
            } else {
                workspace_root.join(p)
            }
        });

        Self {
            allow_file_write,
            allow_hardware_write,
            hitl_token,
            max_output_bytes: DEFAULT_MCP_MAX_OUTPUT_BYTES,
            audit_log_path,
        }
    }

    /// Pure guard verifying whether workspace CoW / artifact file writes are permitted.
    pub fn require_file_write(&self, tool_name: &str, target: Option<&Path>) -> Result<()> {
        if self.allow_file_write {
            return Ok(());
        }
        let suffix = target
            .map(|p| format!(" (target '{}')", p.display()))
            .unwrap_or_default();
        bail!(
            "MCP read-only policy blocked file write for '{tool_name}'{suffix}; restart MCP server with --allow-file-write to permit artifact output."
        )
    }

    /// Pure guard enforcing `--allow-hardware-write` AND constant-time `PANADIGA_MCP_HITL_TOKEN` verification.
    pub fn require_hardware_hitl(
        &self,
        tool_name: &str,
        supplied_token: Option<&str>,
    ) -> Result<()> {
        if !self.allow_hardware_write {
            bail!(
                "MCP policy blocked live hardware operation for '{tool_name}'; restart MCP server with --allow-hardware-write and configure {ENV_MCP_HITL_TOKEN}."
            );
        }
        let expected = self
            .hitl_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "MCP HITL gate blocked '{tool_name}': {ENV_MCP_HITL_TOKEN} is not configured on the MCP server."
                )
            })?;
        let provided = supplied_token
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "MCP HITL gate blocked '{tool_name}': missing required 'hitl_token' argument."
                )
            })?;

        if !constant_time_eq_bytes(expected.as_bytes(), provided.as_bytes()) {
            bail!("MCP HITL gate blocked '{tool_name}': invalid 'hitl_token'.");
        }
        Ok(())
    }
}

/// Pure constant-time byte-slice comparison folding across maximum length without early return.
fn constant_time_eq_bytes(a: &[u8], b: &[u8]) -> bool {
    let max_len = a.len().max(b.len());
    let diff = (0..max_len).fold(std::hint::black_box(a.len() ^ b.len()), |acc, i| {
        let lhs = std::hint::black_box(a.get(i).copied().unwrap_or(0));
        let rhs = std::hint::black_box(b.get(i).copied().unwrap_or(0));
        std::hint::black_box(acc | usize::from(lhs ^ rhs))
    });
    std::hint::black_box(diff) == 0
}

/// Truncates UTF-8 JSON tool responses cleanly at or below `max_bytes`.
#[must_use]
pub fn truncate_tool_output(text: &str, max_bytes: usize) -> String {
    if max_bytes == 0 || text.len() <= max_bytes {
        return text.to_string();
    }
    if max_bytes <= TRUNCATION_NOTICE.len() {
        let end = floor_utf8_boundary(text, max_bytes);
        return text[..end].to_string();
    }
    let body_budget = max_bytes - TRUNCATION_NOTICE.len();
    let end = floor_utf8_boundary(text, body_budget);
    format!("{}{}", &text[..end], TRUNCATION_NOTICE)
}

fn floor_utf8_boundary(text: &str, limit: usize) -> usize {
    let clamped = limit.min(text.len());
    (0..=clamped)
        .rev()
        .find(|&idx| text.is_char_boundary(idx))
        .unwrap_or(0)
}

const MAX_AUDIT_TAIL_BYTES: u64 = 16 * 1024;
static AUDIT_CHAIN_LOCK: Mutex<()> = Mutex::new(());

fn is_valid_sha256_hex(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn acquire_audit_lock_file(audit_path: &Path) -> Result<File> {
    if let Some(parent) = audit_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let file_name = audit_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "audit.jsonl".to_string());
    let lock_path = audit_path.with_file_name(format!("{file_name}.lock"));
    let lock_file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)?;
    lock_file.lock()?;
    Ok(lock_file)
}

fn read_last_audit_entry_hash_checked(path: &Path) -> Result<String> {
    let genesis = "0".repeat(64);
    if !path.exists() {
        return Ok(genesis);
    }
    let mut file = File::open(path)?;
    let file_len = file.metadata()?.len();
    if file_len == 0 {
        return Ok(genesis);
    }
    let seek_pos = if file_len > MAX_AUDIT_TAIL_BYTES {
        file_len.saturating_sub(MAX_AUDIT_TAIL_BYTES + 1)
    } else {
        0
    };
    file.seek(SeekFrom::Start(seek_pos))?;
    let mut tail = Vec::new();
    file.read_to_end(&mut tail)?;
    let slice = if seek_pos > 0 {
        let Some(nl_idx) = tail.iter().position(|&b| b == b'\n') else {
            anyhow::bail!(
                "MCP audit log corruption in '{}': trailing line exceeds {} byte window",
                path.display(),
                MAX_AUDIT_TAIL_BYTES
            );
        };
        &tail[nl_idx + 1..]
    } else {
        tail.as_slice()
    };
    let tail_str = std::str::from_utf8(slice).map_err(|e| {
        anyhow::anyhow!(
            "MCP audit log corruption in '{}' (invalid UTF-8 tail): {e}",
            path.display()
        )
    })?;
    let Some(last_line) = tail_str.lines().rev().find(|l| !l.trim().is_empty()) else {
        return Ok(genesis);
    };
    let parsed: Value = serde_json::from_str(last_line.trim()).map_err(|e| {
        anyhow::anyhow!(
            "MCP audit log corruption in '{}' (invalid trailing JSONL record): {e}",
            path.display()
        )
    })?;
    let hash = parsed
        .get("entry_hash")
        .and_then(Value::as_str)
        .filter(|h| is_valid_sha256_hex(h))
        .ok_or_else(|| {
            anyhow::anyhow!(
                "MCP audit log corruption in '{}': missing or malformed 64-hex entry_hash",
                path.display()
            )
        })?;
    Ok(hash.to_string())
}

fn with_audit_lock<T>(path: &Path, f: impl FnOnce() -> Result<T>) -> Result<T> {
    let _guard = AUDIT_CHAIN_LOCK
        .lock()
        .map_err(|_| anyhow::anyhow!("MCP audit chain mutex poisoned"))?;
    let lock_file = acquire_audit_lock_file(path)?;
    let result = f();
    let unlock_res = lock_file.unlock();
    let val = result?;
    unlock_res?;
    Ok(val)
}

/// Pre-flight verification that the hash-chained MCP audit log is intact and writable before tool execution.
pub fn verify_audit_log_ready(log_path: Option<&Path>) -> Result<()> {
    let Some(path) = log_path else {
        return Ok(());
    };
    with_audit_lock(path, || {
        let _ = read_last_audit_entry_hash_checked(path)?;
        let _file = OpenOptions::new().create(true).append(true).open(path)?;
        Ok(())
    })
}

/// Appends one tamper-evident hash-chained JSONL audit line per `tools/call` without exposing plaintext secrets.
pub fn append_audit_entry(
    log_path: Option<&Path>,
    tool_name: &str,
    args: &Value,
    status: &str,
    detail: Option<&str>,
) -> Result<()> {
    let Some(path) = log_path else {
        return Ok(());
    };
    with_audit_lock(path, || {
        let canonical_args = serde_json::to_vec(args)?;
        let (_, args_sha256) = calculate_hashes(&canonical_args);
        let ts_unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let prev_hash = read_last_audit_entry_hash_checked(path)?;
        let chain_input = format!(
            "{prev_hash}|{ts_unix_ms}|{tool_name}|{args_sha256}|{status}|{}",
            detail.unwrap_or("")
        );
        let (_, entry_hash) = calculate_hashes(chain_input.as_bytes());
        let record = json!({
            "ts_unix_ms": ts_unix_ms,
            "tool": tool_name,
            "args_sha256": args_sha256,
            "status": status,
            "detail": detail,
            "prev_hash": prev_hash,
            "entry_hash": entry_hash,
        });
        let mut file = OpenOptions::new().create(true).append(true).open(path)?;
        writeln!(file, "{record}")?;
        file.sync_data()?;
        Ok(())
    })
}
