//! Tauri 2 IPC Commands for Visual DigaOS SSOT Schema Customizer & Multi-SoC Studio.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;

use panadiga_core::bench::OpKind;
use panadiga_core::constants::resolve_workspace_root;
use panadiga_core::ssot::{
    DIGAOS_SSOT_CONTRACT_HASH, DigaOsConfigSpec, compute_digaos_contract_hash_for_raw,
    generate_digaos_ssot_header_for, generate_digaos_ssot_tables_for,
    generate_ts_digaos_module_for, load_digaos_config_from_root, validate_digaos_config,
};

use crate::state::PanadigaBackendState;

use super::error::{IpcResult, PanadigaIpcError};
use super::hardware_diag::require_destructive_nonce;

const DIGAOS_CFG_REL_PATH: &str = "profiles/digaos/default_digaos_config.json";
const DIGAOS_TS_REL_PATH: &str = "apps/desktop/src/models/generated/digaos.ts";
const DIGAOS_C11_DIR_REL_PATH: &str = "firmware/digaos";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SsotStudioBundleDto {
    pub contract_hash: u32,
    pub contract_hash_hex: String,
    pub config: DigaOsConfigSpec,
    pub raw_json: String,
    pub config_path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SsotStudioValidationDto {
    pub valid: bool,
    pub errors: Vec<String>,
    pub contract_hash: u32,
    pub contract_hash_hex: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SsotStudioSaveResultDto {
    pub saved: bool,
    pub contract_hash: u32,
    pub contract_hash_hex: String,
    pub updated_paths: Vec<String>,
    pub message: String,
}

pub(super) fn resolve_workspace_with_marker(marker: &str) -> PathBuf {
    let root = resolve_workspace_root();
    if root.join(marker).exists() {
        return root;
    }
    #[cfg(debug_assertions)]
    {
        if let Some(manifest_root) = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
            .map(Path::to_path_buf)
            .filter(|dir| dir.join(marker).exists())
        {
            return manifest_root;
        }
    }
    root
}

fn write_synced_file(path: &Path, content: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut file = std::fs::File::create(path)?;
    file.write_all(content)?;
    file.sync_all()
}

static SSOT_WRITE_LOCK: Mutex<()> = Mutex::new(());
static SSOT_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

struct StagedTempCleanup(Vec<PathBuf>);

impl Drop for StagedTempCleanup {
    fn drop(&mut self) {
        for tmp in &self.0 {
            let _ = std::fs::remove_file(tmp);
        }
    }
}

fn atomic_write_bundle_checked(
    targets: &[(&Path, &[u8])],
    fail_commit_at: Option<usize>,
) -> IpcResult<()> {
    let _write_guard = SSOT_WRITE_LOCK
        .lock()
        .map_err(|_| PanadigaIpcError::internal("SSOT atomic write lock poisoned"))?;
    let pid = std::process::id();
    let seq = SSOT_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut originals: Vec<Option<Vec<u8>>> = Vec::with_capacity(targets.len());
    let mut cleanup = StagedTempCleanup(Vec::with_capacity(targets.len()));

    for (idx, (dest, content)) in targets.iter().enumerate() {
        let Some(parent) = dest.parent() else {
            return Err(PanadigaIpcError::io(format!(
                "Invalid target path without parent: '{}'",
                dest.display()
            )));
        };
        std::fs::create_dir_all(parent).map_err(|e| {
            PanadigaIpcError::io(format!(
                "Failed preparing parent directory '{}': {e}",
                parent.display()
            ))
        })?;
        let orig = match std::fs::read(dest) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => {
                return Err(PanadigaIpcError::io(format!(
                    "Failed reading original SSOT file '{}': {e}",
                    dest.display()
                )));
            }
        };
        originals.push(orig);

        let name = dest
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("ssot_target");
        let tmp_path = parent.join(format!(".{name}.panadiga_tmp.{pid}.{seq}.{idx}"));
        cleanup.0.push(tmp_path.clone());
        if let Err(e) = write_synced_file(&tmp_path, content) {
            return Err(PanadigaIpcError::io(format!(
                "Failed staging atomic SSOT file '{}': {e}",
                tmp_path.display()
            )));
        }
    }

    for (idx, ((dest, _), tmp_path)) in targets.iter().zip(cleanup.0.iter()).enumerate() {
        let step_res = if fail_commit_at == Some(idx) {
            Err(std::io::Error::other("injected commit failure"))
        } else {
            std::fs::rename(tmp_path, dest)
        };
        if let Err(err) = step_res {
            let mut rollback_errors: Vec<String> = Vec::new();
            for r_idx in (0..idx).rev() {
                let rollback_dest = targets[r_idx].0;
                match &originals[r_idx] {
                    Some(prev_bytes) => {
                        let rb_tmp =
                            rollback_dest.with_file_name(format!(".ssot_rb.{pid}.{seq}.{r_idx}"));
                        match write_synced_file(&rb_tmp, prev_bytes) {
                            Ok(()) => {
                                if let Err(rb_err) = std::fs::rename(&rb_tmp, rollback_dest) {
                                    let _ = std::fs::remove_file(&rb_tmp);
                                    rollback_errors.push(format!(
                                        "{}: rename rollback failed: {rb_err}",
                                        rollback_dest.display()
                                    ));
                                }
                            }
                            Err(rb_err) => {
                                let _ = std::fs::remove_file(&rb_tmp);
                                rollback_errors.push(format!(
                                    "{}: write rollback failed: {rb_err}",
                                    rollback_dest.display()
                                ));
                            }
                        }
                    }
                    None => {
                        if let Err(rm_err) = std::fs::remove_file(rollback_dest)
                            && rm_err.kind() != std::io::ErrorKind::NotFound
                        {
                            rollback_errors.push(format!(
                                "{}: remove rollback failed: {rm_err}",
                                rollback_dest.display()
                            ));
                        }
                    }
                }
            }
            let rb_suffix = if rollback_errors.is_empty() {
                "rolled back previous targets".to_string()
            } else {
                format!(
                    "rollback encountered errors: {}",
                    rollback_errors.join("; ")
                )
            };
            return Err(PanadigaIpcError::io(format!(
                "Atomic SSOT bundle commit failed at '{}' ({rb_suffix}): {err}",
                dest.display()
            )));
        }
    }
    cleanup.0.clear();
    Ok(())
}

fn studio_workspace_root() -> PathBuf {
    resolve_workspace_with_marker(DIGAOS_CFG_REL_PATH)
}

fn validate_raw_digaos_config_json(
    raw_json: &str,
) -> std::result::Result<(DigaOsConfigSpec, String, u32), Vec<String>> {
    let cfg: DigaOsConfigSpec = match serde_json::from_str(raw_json) {
        Ok(c) => c,
        Err(err) => return Err(vec![format!("Invalid DigaOS JSON schema syntax: {err}")]),
    };
    if let Err(err) = validate_digaos_config(&cfg) {
        return Err(vec![err.to_string()]);
    }
    let pretty = match serde_json::to_string_pretty(&cfg) {
        Ok(text) => format!("{text}\n"),
        Err(err) => return Err(vec![format!("Serialization failure: {err}")]),
    };
    let hash = compute_digaos_contract_hash_for_raw(&pretty);
    Ok((cfg, pretty, hash))
}

/// Loads the canonical declarative `DigaOS` SSOT configuration, hashes, menus, themes, power profiles, and multi-SoC matrix.
#[tauri::command]
pub fn ssot_studio_get_bundle() -> IpcResult<SsotStudioBundleDto> {
    let root = studio_workspace_root();
    let cfg_path = root.join(DIGAOS_CFG_REL_PATH);
    let raw_json = std::fs::read_to_string(&cfg_path)
        .unwrap_or_else(|_| panadiga_core::ssot::DEFAULT_DIGAOS_CONFIG_JSON.to_string());
    let config = load_digaos_config_from_root(&root)
        .map_err(|err| PanadigaIpcError::validation(err.to_string()))?;
    let hash = compute_digaos_contract_hash_for_raw(&raw_json);
    Ok(SsotStudioBundleDto {
        contract_hash: hash,
        contract_hash_hex: format!("0x{hash:08X}"),
        config,
        raw_json,
        config_path: cfg_path.to_string_lossy().into_owned(),
    })
}

/// Validates proposed custom `DigaOS` SSOT JSON fail-closed against hardware/silicon invariants without writing disk.
#[tauri::command]
pub fn ssot_studio_validate_config(config_json: String) -> IpcResult<SsotStudioValidationDto> {
    match validate_raw_digaos_config_json(&config_json) {
        Ok((_, _, hash)) => Ok(SsotStudioValidationDto {
            valid: true,
            errors: Vec::new(),
            contract_hash: hash,
            contract_hash_hex: format!("0x{hash:08X}"),
        }),
        Err(errors) => Ok(SsotStudioValidationDto {
            valid: false,
            errors,
            contract_hash: DIGAOS_SSOT_CONTRACT_HASH,
            contract_hash_hex: format!("0x{DIGAOS_SSOT_CONTRACT_HASH:08X}"),
        }),
    }
}

/// Nonce-gated atomic save of custom `DigaOS` SSOT JSON with immediate C11 + TypeScript codegen synchronization.
#[tauri::command]
pub fn ssot_studio_save_custom_config(
    state: tauri::State<'_, PanadigaBackendState>,
    config_json: String,
    nonce_id: Option<String>,
) -> IpcResult<SsotStudioSaveResultDto> {
    let (cfg, pretty, hash) = validate_raw_digaos_config_json(&config_json)
        .map_err(|errs| PanadigaIpcError::validation(errs.join("; ")))?;

    let hash_hex = format!("0x{hash:08X}");
    let digest = panadiga_core::bench::canonical_nonce_digest("digaos_ssot", &hash_hex);
    require_destructive_nonce(
        state.inner(),
        nonce_id.as_deref(),
        OpKind::ProfilePromote,
        "digaos_ssot",
        &digest,
    )?;

    let root = studio_workspace_root();
    let cfg_path = root.join(DIGAOS_CFG_REL_PATH);
    if !cfg_path.is_file() {
        return Err(PanadigaIpcError::validation(format!(
            "Workspace root inválido: arquivo SSOT '{}' não encontrado (defina PANADIGA_WORKSPACE_ROOT).",
            cfg_path.display()
        )));
    }

    let c11_header_path = root
        .join(DIGAOS_C11_DIR_REL_PATH)
        .join("generated/digaos_ssot.h");
    let c11_tables_path = root
        .join(DIGAOS_C11_DIR_REL_PATH)
        .join("generated/digaos_ssot_tables.c");
    let ts_path = root.join(DIGAOS_TS_REL_PATH);

    let c11_header_out = generate_digaos_ssot_header_for(&cfg, hash);
    let c11_tables_out = generate_digaos_ssot_tables_for(&cfg);
    let ts_out = generate_ts_digaos_module_for(&cfg, hash);

    let bundle_targets: [(&Path, &[u8]); 4] = [
        (&cfg_path, pretty.as_bytes()),
        (&c11_header_path, c11_header_out.as_bytes()),
        (&c11_tables_path, c11_tables_out.as_bytes()),
        (&ts_path, ts_out.as_bytes()),
    ];
    atomic_write_bundle_checked(&bundle_targets, None)?;

    let updated_paths = vec![
        DIGAOS_CFG_REL_PATH.to_string(),
        DIGAOS_TS_REL_PATH.to_string(),
        "firmware/digaos/generated/digaos_ssot.h".to_string(),
        "firmware/digaos/generated/digaos_ssot_tables.c".to_string(),
    ];

    Ok(SsotStudioSaveResultDto {
        saved: true,
        contract_hash: hash,
        contract_hash_hex: hash_hex.clone(),
        updated_paths,
        message: format!(
            "Saved DigaOS SSOT configuration cleanly (DIGAOS_SSOT_CONTRACT_HASH {hash_hex})."
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::{atomic_write_bundle_checked, ssot_studio_get_bundle, ssot_studio_validate_config};

    #[test]
    fn studio_bundle_loads_and_blocks_lethal_mmio_and_ipl_writes() {
        let bundle = ssot_studio_get_bundle().expect("bundle");
        assert_eq!(bundle.config.prompt, "DIGAOS>");
        assert!(
            bundle
                .config
                .soc_targets
                .iter()
                .any(|s| s.soc_core_id == "mn10300_am34")
        );

        let mut cfg = bundle.config.clone();
        cfg.power_profiles[0]
            .allowed_mmio_writes
            .push(panadiga_core::ssot::DigaOsMmioRangeSpec {
                start: 0xC000_100C,
                size: 4,
                note: "lethal probe".to_string(),
            });
        let bad_json = serde_json::to_string(&cfg).expect("serialize");
        let res = ssot_studio_validate_config(bad_json).expect("validate");
        assert!(!res.valid);
        assert!(
            res.errors.iter().any(|e| e.contains("0xC000100C")),
            "errors={:?}",
            res.errors
        );

        let mut ipl_cfg = bundle.config;
        ipl_cfg.power_profiles[0].allowed_mmio_writes.push(
            panadiga_core::ssot::DigaOsMmioRangeSpec {
                start: 0x8000_0000,
                size: 4,
                note: "ipl block".to_string(),
            },
        );
        let res_ipl = ssot_studio_validate_config(serde_json::to_string(&ipl_cfg).expect("json"))
            .expect("validate ipl");
        assert!(!res_ipl.valid);
    }

    #[test]
    fn atomic_write_bundle_rolls_back_all_targets_on_mid_commit_failure() {
        struct TempDirGuard(std::path::PathBuf);
        impl Drop for TempDirGuard {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let dir_path =
            std::env::temp_dir().join(format!("panadiga_ssot_atomic_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir_path);
        std::fs::create_dir_all(&dir_path).expect("tempdir");
        let guard = TempDirGuard(dir_path.clone());

        let p0 = guard.0.join("default_digaos_config.json");
        let p1 = guard.0.join("generated/digaos_ssot.h");
        let p2 = guard.0.join("generated/digaos.ts");
        std::fs::create_dir_all(p1.parent().unwrap()).unwrap();
        std::fs::write(&p0, b"ORIG_JSON").unwrap();
        std::fs::write(&p1, b"ORIG_H").unwrap();
        std::fs::write(&p2, b"ORIG_TS").unwrap();

        let targets = [
            (p0.as_path(), b"NEW_JSON".as_slice()),
            (p1.as_path(), b"NEW_H".as_slice()),
            (p2.as_path(), b"NEW_TS".as_slice()),
        ];
        let err = atomic_write_bundle_checked(&targets, Some(1))
            .expect_err("mid-commit error must trigger rollback");
        assert!(err.to_string().contains("rolled back"), "{err}");

        assert_eq!(std::fs::read(&p0).unwrap(), b"ORIG_JSON");
        assert_eq!(std::fs::read(&p1).unwrap(), b"ORIG_H");
        assert_eq!(std::fs::read(&p2).unwrap(), b"ORIG_TS");

        atomic_write_bundle_checked(&targets, None).expect("clean commit succeeds");
        assert_eq!(std::fs::read(&p0).unwrap(), b"NEW_JSON");
        assert_eq!(std::fs::read(&p1).unwrap(), b"NEW_H");
        assert_eq!(std::fs::read(&p2).unwrap(), b"NEW_TS");
    }
}
