//! Tauri IPC commands for Spansion S29JL064H NVRAM inspection, cleaning, and Copy-on-Write patching.

use std::path::{Path, PathBuf};

use crate::commands::constants::{AM34_NVRAM_BASE, DEFAULT_LIVE_NVRAM_LABEL};
use crate::commands::dto::{NvramCleanReport, resolve_default_flash_path};
use crate::commands::error::{IpcResult, PanadigaIpcError};
use crate::commands::frm_pack::{resolve_safe_read_path, resolve_write_path};
use panadiga_core::nvram::NvramPolicyOptions;
use panadiga_core::ssot::LabOverride;

fn resolve_nvram_io_paths(
    input_path: &str,
    output_path: Option<&str>,
) -> IpcResult<(PathBuf, Option<PathBuf>)> {
    let in_p = resolve_safe_read_path(input_path)?;
    let out_p = output_path
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(resolve_write_path)
        .transpose()?;
    Ok((in_p, out_p))
}

/// Surgically cleans and audits flash dump NVRAM emulation partitions under CapabilityGate policy.
#[tauri::command]
pub fn clean_nvram_command(
    input_path: String,
    output_path: Option<String>,
    model_id: Option<String>,
    lab_override: Option<LabOverride>,
) -> IpcResult<NvramCleanReport> {
    let (in_p, out_p) = resolve_nvram_io_paths(&input_path, output_path.as_deref())?;
    let policy = NvramPolicyOptions {
        model_id: model_id.as_deref(),
        lab_override: lab_override.as_ref(),
    };
    panadiga_core::nvram::clean_flash_nvram_with_policy(&in_p, out_p.as_deref(), &policy)
        .map_err(PanadigaIpcError::from)
}

/// Frontend `analyze_flash_dump` command (non-destructive C0 inspection).
#[tauri::command]
pub fn analyze_flash_dump(input_path: Option<String>) -> IpcResult<NvramCleanReport> {
    let path = resolve_default_flash_path(input_path);
    let in_p = resolve_safe_read_path(&path)?;
    panadiga_core::nvram::inspect_flash_nvram(&in_p).map_err(PanadigaIpcError::from)
}

/// Frontend `clean_nvram` command (surgical NVRAM reset to 0xFF under policy gate).
#[tauri::command]
pub fn clean_nvram(
    input_path: Option<String>,
    output_path: Option<String>,
    model_id: Option<String>,
    lab_override: Option<LabOverride>,
) -> IpcResult<NvramCleanReport> {
    let path = resolve_default_flash_path(input_path);
    let in_p = resolve_safe_read_path(&path)?;
    let out = output_path.unwrap_or_else(|| {
        let parent = in_p.parent().unwrap_or_else(|| Path::new("."));
        let stem = in_p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("flash_dump");
        parent
            .join(format!("{stem}_CLEAN.bin"))
            .to_string_lossy()
            .to_string()
    });
    clean_nvram_command(
        in_p.to_string_lossy().into_owned(),
        Some(out),
        model_id,
        lab_override,
    )
}

/// Guarded copy-on-write patch within verified writable NVRAM microsectors; IPL stays read-only.
#[tauri::command]
pub fn patch_nvram_command(
    input_path: String,
    output_path: Option<String>,
    nvram_offset: u32,
    patch_hex: String,
    model_id: Option<String>,
    lab_override: Option<LabOverride>,
) -> IpcResult<NvramCleanReport> {
    let patch_bytes = panadiga_core::re::matshita_emu::parse_hex_payload(patch_hex.trim())
        .map_err(|e| {
            PanadigaIpcError::validation(format!("Payload hex inválido para NVRAM: {e}"))
        })?;
    let (in_p, out_p) = resolve_nvram_io_paths(input_path.trim(), output_path.as_deref())?;
    let policy = NvramPolicyOptions {
        model_id: model_id.as_deref(),
        lab_override: lab_override.as_ref(),
    };
    panadiga_core::nvram::patch_flash_nvram_with_policy(
        &in_p,
        out_p.as_deref(),
        nvram_offset as usize,
        &patch_bytes,
        &policy,
    )
    .map_err(PanadigaIpcError::from)
}

/// Audits a live NVRAM byte slice captured in-circuit via Pico (P7501 UART) / Android USB-OTG / BLE NUS.
#[tauri::command]
pub fn analyze_live_nvram_bytes(
    bytes: Vec<u8>,
    base_bus_address: Option<u32>,
    source_label: Option<String>,
) -> IpcResult<panadiga_core::nvram::NvramCleanReport> {
    let base_addr = base_bus_address.unwrap_or(AM34_NVRAM_BASE);
    let label = source_label.unwrap_or_else(|| DEFAULT_LIVE_NVRAM_LABEL.to_string());
    panadiga_core::nvram::inspect_partial_nvram_capture(&bytes, base_addr, &label)
        .map_err(PanadigaIpcError::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nvram_ipc_commands_reject_path_traversal_and_outside_roots() {
        assert!(analyze_flash_dump(Some("../outside_flash.bin".into())).is_err());
        assert!(clean_nvram_command("../outside_flash.bin".into(), None, None, None).is_err());
        assert!(
            clean_nvram_command(
                "firmware_and_images/missing.bin".into(),
                Some("../../etc/evil.bin".into()),
                None,
                None
            )
            .is_err()
        );
        assert!(
            patch_nvram_command(
                "../outside_flash.bin".into(),
                None,
                0,
                "FF".into(),
                None,
                None
            )
            .is_err()
        );
    }
}
