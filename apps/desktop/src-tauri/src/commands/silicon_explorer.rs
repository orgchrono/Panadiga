//! Tauri 2 IPC Commands for Hot Bare-Metal Silicon Explorer (`ndb>` over PicoFW `BRIDGE`).

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};

use serde::Serialize;

use panadiga_core::bench::OpKind;
use panadiga_core::crypto::parse_u32_radix;
use panadiga_core::pico::decode_captured_log_bytes;
use panadiga_core::pico::ndb::{
    NdbAccessKind, NdbDdResult, NdbLogReplaySummary, NdbSession, RollbackReport,
    SerialNdbTransport, VolatileDiffEntry, VolatileDiffReport, VolatilePatchOp, diff_dd_snapshots,
    parse_ndb_dd_output, replay_ndb_evidence_log, validate_ndb_access,
};

use crate::state::PanadigaBackendState;

use super::error::{IpcResult, PanadigaIpcError};
use super::hardware::run_blocking;
use super::hardware_diag::require_destructive_nonce;
use super::ssot_studio::resolve_workspace_with_marker;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SiliconBarrierCheckDto {
    pub allowed: bool,
    pub normalized_addr_hex: String,
    pub reason: String,
}

fn explorer_workspace_root() -> PathBuf {
    resolve_workspace_with_marker("docs/evidence")
}

fn resolve_evidence_log_path(root: &Path, log_kind: &str) -> IpcResult<PathBuf> {
    let clean = log_kind.trim();
    let rel = match clean {
        "volatile_patch" => "docs/evidence/com10_live_volatile_patch_20261124.log",
        "video_osd_diag" => "docs/evidence/com10_live_video_osd_diag_20261124.log",
        other => {
            let norm = other.replace('\\', "/");
            let allowed_prefix =
                norm.starts_with("docs/debug_logs/") || norm.starts_with("docs/evidence/");
            let allowed_ext = norm.to_ascii_lowercase().ends_with(".log");
            if norm.is_empty()
                || norm.contains("..")
                || norm.contains(':')
                || !allowed_prefix
                || !allowed_ext
            {
                return Err(PanadigaIpcError::validation(
                    "Invalid evidence log identifier; allowed keys: volatile_patch, video_osd_diag, or docs/{debug_logs,evidence}/*.log relative path.",
                ));
            }
            other
        }
    };
    Ok(root.join(rel))
}

fn decode_patch_hex_bytes(hex_raw: &str, width: &str) -> IpcResult<(VolatilePatchOp, u32)> {
    let clean: String = hex_raw
        .trim()
        .trim_start_matches("0x")
        .trim_start_matches("0X")
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '_')
        .collect();
    if clean.is_empty()
        || !clean.len().is_multiple_of(2)
        || !clean.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(PanadigaIpcError::validation(
            "Invalid volatile hex patch payload: expected even hex byte string (e.g. '40F0' or '40 80').",
        ));
    }
    let bytes = hex::decode(&clean)
        .map_err(|e| PanadigaIpcError::validation(format!("Hex decode failed: {e}")))?;
    let len = bytes.len() as u32;
    let dummy_op = if width.eq_ignore_ascii_case("u16") && bytes.len() == 2 {
        VolatilePatchOp::write_u16(0, u16::from_le_bytes([bytes[0], bytes[1]]))
    } else {
        VolatilePatchOp::write_bytes(0, bytes)
    };
    Ok((dummy_op, len))
}

/// Deterministically replays a saved COM10 `ndb>` evidence capture (`volatile_patch` or `video_osd_diag`).
#[tauri::command]
pub fn silicon_explorer_replay_log(log_kind: String) -> IpcResult<NdbLogReplaySummary> {
    let root = explorer_workspace_root();
    let candidate = resolve_evidence_log_path(&root, &log_kind)?;
    let path = crate::commands::frm_pack::resolve_safe_read_path(&candidate.to_string_lossy())?;
    let raw_bytes = std::fs::read(&path).map_err(|e| {
        PanadigaIpcError::io(format!(
            "Failed reading evidence log '{}': {e}",
            path.display()
        ))
    })?;
    let raw_text = decode_captured_log_bytes(&raw_bytes);
    let source_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("evidence.log");
    replay_ndb_evidence_log(&raw_text, source_name)
        .map_err(|e| PanadigaIpcError::validation(e.to_string()))
}

/// Validates read/write intent against `0xC000100C`, `0xDC0F0000..0xDC0F0FFF`, BCU `0xD4004000`, and `CS0` NOR.
#[tauri::command]
pub fn silicon_explorer_validate_address(
    addr_hex: String,
    byte_len: usize,
    access_kind: String,
) -> IpcResult<SiliconBarrierCheckDto> {
    let addr = parse_u32_radix(&addr_hex)
        .map_err(|e| PanadigaIpcError::validation(format!("Invalid address '{addr_hex}': {e}")))?;
    let kind = if access_kind.eq_ignore_ascii_case("write") {
        NdbAccessKind::Write
    } else {
        NdbAccessKind::Read
    };
    let normalized = format!("0x{addr:08X}");
    match validate_ndb_access(addr, byte_len.max(1), kind) {
        Ok(()) => Ok(SiliconBarrierCheckDto {
            allowed: true,
            normalized_addr_hex: normalized.clone(),
            reason: format!(
                "SAFE: {kind:?} access permitted at {normalized} (+{} B).",
                byte_len.max(1)
            ),
        }),
        Err(err) => Ok(SiliconBarrierCheckDto {
            allowed: false,
            normalized_addr_hex: normalized,
            reason: err.to_string(),
        }),
    }
}

/// Computes an exact LE byte-level hot-diff between two raw `ndb> dd` captures.
#[tauri::command]
pub fn silicon_explorer_diff_snapshots(
    before_raw: String,
    after_raw: String,
) -> IpcResult<Vec<VolatileDiffEntry>> {
    let before = parse_ndb_dd_output(&before_raw)
        .map_err(|e| PanadigaIpcError::validation(format!("Invalid before snapshot: {e}")))?;
    let after = parse_ndb_dd_output(&after_raw)
        .map_err(|e| PanadigaIpcError::validation(format!("Invalid after snapshot: {e}")))?;
    diff_dd_snapshots(&before, &after).map_err(|e| PanadigaIpcError::validation(e.to_string()))
}

fn with_live_ndb_session<T, F>(
    backend: &PanadigaBackendState,
    port_name: &str,
    op: F,
) -> IpcResult<T>
where
    F: FnOnce(&mut NdbSession<SerialNdbTransport>) -> anyhow::Result<T>,
{
    let clean_port = crate::pico::types::extract_port_name(port_name);
    if clean_port.is_empty() {
        return Err(PanadigaIpcError::validation(
            "portName obrigatório para sessão ao vivo ndb>.",
        ));
    }
    backend.with_exclusive_serial(&clean_port, || {
        let transport = SerialNdbTransport::connect_and_enter_bridge(&clean_port)
            .map_err(|e| PanadigaIpcError::serial(e.to_string()))?;
        let mut session = NdbSession::new(transport);
        let result = op(&mut session).map_err(|e| PanadigaIpcError::serial(e.to_string()));
        let mut tr = session.into_transport();
        let _ = tr.close_safely();
        result
    })
}

/// Captures a read-only `ndb> dd` word dump from live AM34 hardware over `PicoFW` `BRIDGE` (obeying `STANDBY_GATE_STOP`).
#[tauri::command]
pub async fn silicon_explorer_live_snapshot(
    state: tauri::State<'_, PanadigaBackendState>,
    port_name: String,
    addr_hex: String,
    byte_len: usize,
) -> IpcResult<NdbDdResult> {
    let addr = parse_u32_radix(&addr_hex).map_err(|e| {
        PanadigaIpcError::validation(format!("Invalid hex address '{addr_hex}': {e}"))
    })?;
    let eff_len = byte_len.clamp(4, 256);
    validate_ndb_access(addr, eff_len, NdbAccessKind::Read)
        .map_err(|e| PanadigaIpcError::validation(e.to_string()))?;

    let backend = state.inner().clone();
    run_blocking(move || {
        with_live_ndb_session(&backend, &port_name, |s| s.read_words(addr, eff_len))
    })
    .await
}

/// Nonce-gated volatile SDRAM/MMIO patch with pre/post `dd` verification and reverse-order undo journaling.
#[tauri::command]
pub async fn silicon_explorer_apply_volatile_patch(
    state: tauri::State<'_, PanadigaBackendState>,
    port_name: String,
    addr_hex: String,
    patch_hex: String,
    width: String,
    confirm_volatile: bool,
    nonce_id: Option<String>,
) -> IpcResult<VolatileDiffReport> {
    if !confirm_volatile {
        return Err(PanadigaIpcError::validation(
            "Explicit volatile write confirmation checkbox is required before touching AM34 SDRAM/MMIO.",
        ));
    }
    let clean_port = crate::pico::types::extract_port_name(&port_name);
    if clean_port.is_empty() {
        return Err(PanadigaIpcError::validation(
            "portName obrigatório para patch volátil SDRAM/MMIO.",
        ));
    }
    let addr = parse_u32_radix(&addr_hex).map_err(|e| {
        PanadigaIpcError::validation(format!("Invalid hex address '{addr_hex}': {e}"))
    })?;
    let normalized_patch = patch_hex.trim().to_ascii_uppercase();
    let clean_width = width.trim().to_ascii_lowercase();
    let (template_op, byte_len) = decode_patch_hex_bytes(&normalized_patch, &clean_width)?;
    validate_ndb_access(addr, byte_len as usize, NdbAccessKind::Write)
        .map_err(|e| PanadigaIpcError::validation(e.to_string()))?;

    let target_label = format!("0x{addr:08X}");
    let nonce_payload = format!("{clean_port}:{clean_width}:{normalized_patch}");
    let digest = panadiga_core::bench::canonical_nonce_digest("ndb_volatile_patch", &nonce_payload);
    require_destructive_nonce(
        state.inner(),
        nonce_id.as_deref(),
        OpKind::RamProbe,
        &target_label,
        &digest,
    )?;

    let op = VolatilePatchOp {
        addr,
        width: template_op.width,
        bytes: template_op.bytes,
    };

    let backend = state.inner().clone();
    let silicon_undo = state.silicon_undo.clone();
    run_blocking(move || {
        let report = with_live_ndb_session(&backend, &clean_port, |s| {
            s.apply_patches_with_diff(std::slice::from_ref(&op))
        })?;

        let before_bytes: Vec<u8> = report
            .before_snapshots
            .first()
            .map(|snap| {
                let aligned_base = addr & !3u32;
                let off = (addr - aligned_base) as usize;
                snap.bytes
                    .get(off..off + op.bytes.len())
                    .unwrap_or(&[])
                    .to_vec()
            })
            .unwrap_or_default();
        if before_bytes.len() == op.bytes.len() {
            silicon_undo.with_lock(|guard| {
                guard.push(VolatilePatchOp {
                    addr,
                    width: op.width,
                    bytes: before_bytes,
                });
            });
        }
        Ok(report)
    })
    .await
}

/// Nonce-gated reverse-order rollback of volatile SDRAM/MMIO mutations recorded in the current session.
#[tauri::command]
pub async fn silicon_explorer_rollback(
    state: tauri::State<'_, PanadigaBackendState>,
    port_name: String,
    nonce_id: Option<String>,
) -> IpcResult<RollbackReport> {
    let clean_port = crate::pico::types::extract_port_name(&port_name);
    if clean_port.is_empty() {
        return Err(PanadigaIpcError::validation(
            "portName obrigatório para rollback SDRAM/MMIO.",
        ));
    }
    let has_pending = state.silicon_undo.with_lock(|guard| !guard.is_empty());
    if !has_pending {
        return Err(PanadigaIpcError::validation(
            "No live volatile SDRAM/MMIO patches recorded to rollback in this session.",
        ));
    }
    let rollback_digest = panadiga_core::bench::canonical_nonce_digest("ndb_rollback", &clean_port);
    require_destructive_nonce(
        state.inner(),
        nonce_id.as_deref(),
        OpKind::RamProbe,
        "ndb_rollback",
        &rollback_digest,
    )?;

    let backend = state.inner().clone();
    let silicon_undo = state.silicon_undo.clone();
    run_blocking(move || {
        let pending_ops: Vec<VolatilePatchOp> = silicon_undo.with_lock(|guard| guard.clone());
        if pending_ops.is_empty() {
            return Err(PanadigaIpcError::validation(
                "No live volatile SDRAM/MMIO patches recorded to rollback in this session.",
            ));
        }
        let reverse_ops: Vec<VolatilePatchOp> = pending_ops.iter().rev().cloned().collect();
        let diff = with_live_ndb_session(&backend, &clean_port, |s| {
            s.apply_patches_with_diff(&reverse_ops)
        })?;
        let restored_bytes = reverse_ops.iter().map(|op| op.bytes.len()).sum();
        silicon_undo.with_lock(|guard| {
            for rb in &pending_ops {
                if let Some(pos) = guard.iter().position(|entry| {
                    entry.addr == rb.addr && entry.width == rb.width && entry.bytes == rb.bytes
                }) {
                    guard.remove(pos);
                }
            }
        });
        Ok(RollbackReport {
            restored_ops: reverse_ops.len(),
            restored_bytes,
            verified_clean: !diff.after_snapshots.is_empty(),
        })
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::{
        OpKind, PanadigaBackendState, Path, VolatilePatchOp, parse_u32_radix,
        require_destructive_nonce, resolve_evidence_log_path, silicon_explorer_replay_log,
        silicon_explorer_validate_address,
    };

    #[test]
    fn silicon_explorer_replays_live_logs_and_blocks_dangerous_regions() {
        let vol = silicon_explorer_replay_log("volatile_patch".to_string()).expect("volatile");
        assert!(vol.main3060np_osd_caveat.is_some());
        assert!(!vol.dd_reads.is_empty());

        let diag = silicon_explorer_replay_log("video_osd_diag".to_string()).expect("diag");
        assert!(diag.bcu_fault.is_some());
        assert!(diag.standby_gate_tripped);

        for (addr, kind) in [
            ("0xC000100C", "read"),
            ("0xDC0F0000", "write"),
            ("0xD4004000", "read"),
            ("0x80000000", "write"),
            ("0x84000000", "write"),
        ] {
            let chk = silicon_explorer_validate_address(addr.into(), 4, kind.into()).expect("chk");
            assert!(!chk.allowed, "must block {kind} at {addr}");
        }
    }

    #[test]
    fn silicon_explorer_nonce_normalizes_canonical_hex_and_blocks_missing_or_mismatched_nonce() {
        let state = PanadigaBackendState::default();
        let other_state = PanadigaBackendState::default();
        state
            .silicon_undo
            .with_lock(|guard| guard.push(VolatilePatchOp::write_u16(0x9050_0000, 0x40F0)));
        assert!(other_state.silicon_undo.with_lock(|guard| guard.is_empty()));

        let canonical_target = format!("0x{:08X}", parse_u32_radix("0x570df34a").unwrap());
        let patch_digest =
            panadiga_core::bench::canonical_nonce_digest("ndb_volatile_patch", "COM10:u16:40F0");
        assert!(
            crate::commands::hardware_diag::issue_operation_nonce_with_state(
                &state,
                &crate::commands::hardware_diag::RequestOperationNonceDto {
                    op_kind: OpKind::RamProbe,
                    target: canonical_target.clone(),
                    input_sha256: "40F0".to_string(),
                },
            )
            .is_err()
        );
        let challenge = crate::commands::hardware_diag::issue_operation_nonce_with_state(
            &state,
            &crate::commands::hardware_diag::RequestOperationNonceDto {
                op_kind: OpKind::RamProbe,
                target: canonical_target.clone(),
                input_sha256: patch_digest.clone(),
            },
        )
        .expect("issue nonce");
        assert!(
            require_destructive_nonce(
                &state,
                None,
                OpKind::RamProbe,
                &canonical_target,
                &patch_digest,
            )
            .is_err()
        );
        assert!(
            require_destructive_nonce(
                &state,
                Some(&challenge.nonce_id),
                OpKind::RamProbe,
                &canonical_target,
                &patch_digest,
            )
            .is_ok()
        );
        assert!(
            require_destructive_nonce(
                &state,
                Some(&challenge.nonce_id),
                OpKind::RamProbe,
                &canonical_target,
                &patch_digest,
            )
            .is_err()
        );
    }

    #[test]
    fn resolve_evidence_log_path_allows_only_log_files_under_curated_dirs() {
        let root = Path::new(".");
        assert!(resolve_evidence_log_path(root, "docs/debug_logs/sample.log").is_ok());
        assert!(resolve_evidence_log_path(root, "docs/evidence/sample.log").is_ok());
        assert!(resolve_evidence_log_path(root, "volatile_patch").is_ok());
        assert!(resolve_evidence_log_path(root, "docs/INDEX.md").is_err());
        assert!(resolve_evidence_log_path(root, "docs/evidence/bgo.json").is_err());
        assert!(resolve_evidence_log_path(root, "docs/../Cargo.toml").is_err());
    }
}
