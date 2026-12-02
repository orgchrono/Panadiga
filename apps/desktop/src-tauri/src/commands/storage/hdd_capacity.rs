//! Tauri IPC commands for physical drive discovery, guarded MEIHDFS writing, and HDD capacity unlocking.

use crate::commands::constants::{
    CANDIDATE_HDD_IMAGE_PATHS, CANDIDATE_MAIN_CAPACITY_PATHS, DEFAULT_HDD_IMAGE_PATH,
};
use crate::commands::dto::resolve_candidate;
use crate::commands::error::{IpcResult, PanadigaIpcError};

/// Discovers connected physical storage drives & mounted volumes (optionally filtered by role).
#[tauri::command]
pub fn list_physical_drives(
    role: Option<String>,
) -> IpcResult<Vec<panadiga_core::hdd::PhysicalDriveInfo>> {
    let parsed_role = role
        .as_deref()
        .and_then(|r| match r.trim().to_ascii_lowercase().as_str() {
            "hdd" | "hard_disk" | "harddisk" => {
                Some(panadiga_core::hdd::StorageMediaRole::HardDisk)
            }
            "sd" | "sd_card" | "sdcard" | "mmc" => {
                Some(panadiga_core::hdd::StorageMediaRole::SdCard)
            }
            "system" | "os" => Some(panadiga_core::hdd::StorageMediaRole::SystemOs),
            _ => None,
        });
    panadiga_core::hdd::list_drives_by_role(parsed_role).map_err(PanadigaIpcError::from)
}

/// Dedicated enumerator discovering Hard Disk Drives (SATA/PATA/NVMe/USB enclosures).
#[tauri::command]
pub fn list_hdd_drives() -> IpcResult<Vec<panadiga_core::hdd::PhysicalDriveInfo>> {
    panadiga_core::hdd::list_hard_disk_drives().map_err(PanadigaIpcError::from)
}

/// Dedicated enumerator discovering SD Cards and removable flash media.
#[tauri::command]
pub fn list_sd_card_drives() -> IpcResult<Vec<panadiga_core::hdd::PhysicalDriveInfo>> {
    panadiga_core::hdd::list_sd_card_drives().map_err(PanadigaIpcError::from)
}

pub(super) fn require_hdd_write_nonce(
    state: &tauri::State<'_, crate::state::PanadigaBackendState>,
    nonce_id: Option<&str>,
    device_path: &str,
    domain: &str,
    payload: &str,
) -> IpcResult<()> {
    let digest = panadiga_core::bench::canonical_nonce_digest(domain, payload);
    crate::commands::hardware_diag::require_destructive_nonce(
        state.inner(),
        nonce_id,
        panadiga_core::bench::OpKind::NorWrite,
        device_path.trim(),
        &digest,
    )
}

/// Unmounts non-OS partitions of `device_path` (e.g. via `udisksctl` / `umount` on Linux).
#[tauri::command]
pub fn unmount_physical_drive(
    state: tauri::State<'_, crate::state::PanadigaBackendState>,
    device_path: String,
    nonce_id: Option<String>,
) -> IpcResult<Vec<String>> {
    require_hdd_write_nonce(
        &state,
        nonce_id.as_deref(),
        &device_path,
        "hdd_unmount",
        device_path.trim(),
    )?;
    panadiga_core::hdd::unmount_drive_partitions(&device_path).map_err(PanadigaIpcError::from)
}

/// Formats a physical disk with procedural MEIHDFS filesystem structures (mkfs.meihdfs).
#[tauri::command]
pub fn format_hdd_meihdfs(
    state: tauri::State<'_, crate::state::PanadigaBackendState>,
    device_path: String,
    total_sectors: u64,
    confirmation_token: String,
    nonce_id: Option<String>,
) -> IpcResult<panadiga_core::hdd::DriveWriteReport> {
    let sectors_payload = total_sectors.to_string();
    require_hdd_write_nonce(
        &state,
        nonce_id.as_deref(),
        &device_path,
        "hdd_format_meihdfs",
        &sectors_payload,
    )?;
    let layout = panadiga_core::hdd::mkfs::generate_meihdfs_layout(total_sectors, None)?;
    panadiga_core::hdd::write_meihdfs_procedural_to_drive(
        &device_path,
        &layout,
        &confirmation_token,
    )
    .map_err(PanadigaIpcError::from)
}

/// Safely writes an existing raw image file to a verified physical drive.
#[tauri::command]
pub fn write_hdd_image(
    state: tauri::State<'_, crate::state::PanadigaBackendState>,
    device_path: String,
    image_path: Option<String>,
    confirmation_token: String,
    nonce_id: Option<String>,
) -> IpcResult<panadiga_core::hdd::DriveWriteReport> {
    let input_ref = image_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("default_hdd_image");
    require_hdd_write_nonce(
        &state,
        nonce_id.as_deref(),
        &device_path,
        "hdd_write_image",
        input_ref,
    )?;
    let img_path = match image_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => crate::commands::frm_pack::resolve_safe_read_path(raw)?,
        None => std::path::PathBuf::from(resolve_candidate(
            CANDIDATE_HDD_IMAGE_PATHS,
            DEFAULT_HDD_IMAGE_PATH,
        )),
    };
    let buf = panadiga_core::hdd::open_image_buffer(&img_path).map_err(|e| {
        PanadigaIpcError::io(format!(
            "Failed reading image file {}: {e}",
            img_path.display()
        ))
    })?;
    panadiga_core::hdd::write_raw_image_to_drive(&device_path, &buf, &confirmation_token)
        .map_err(PanadigaIpcError::from)
}

/// Atomically restores primary MEIHDFS structures from dual redundancy mirrors.
#[tauri::command]
pub fn restore_hdd_mirrors(
    state: tauri::State<'_, crate::state::PanadigaBackendState>,
    device_path: String,
    confirmation_token: String,
    nonce_id: Option<String>,
) -> IpcResult<panadiga_core::hdd::DriveWriteReport> {
    require_hdd_write_nonce(
        &state,
        nonce_id.as_deref(),
        &device_path,
        "hdd_restore_mirrors",
        device_path.trim(),
    )?;
    panadiga_core::hdd::restore_meihdfs_from_mirrors(&device_path, &confirmation_token)
        .map_err(PanadigaIpcError::from)
}

fn resolve_default_main_capacity_path(input_path: Option<String>) -> String {
    if let Some(p) = input_path.filter(|s| !s.trim().is_empty()) {
        return p;
    }
    resolve_candidate(
        CANDIDATE_MAIN_CAPACITY_PATHS,
        CANDIDATE_MAIN_CAPACITY_PATHS[0],
    )
}

/// Inspects `src/hdd_cmd.c` (`MaxProductLBA`) HDD capacity ceiling in a MAIN binary, EXTRHEAD Partition 1, or HDD image.
#[tauri::command]
pub fn inspect_hdd_capacity_patch(
    input_path: Option<String>,
) -> IpcResult<panadiga_core::hdd::MainCapacityInspectionReport> {
    let resolved = resolve_default_main_capacity_path(input_path);
    let safe_in = crate::commands::frm_pack::resolve_safe_read_path(&resolved)?;
    panadiga_core::hdd::inspect_main_hdd_capacity(&safe_in).map_err(PanadigaIpcError::from)
}

/// Applies a dynamic or fixed GB HDD capacity patch (`src/hdd_cmd.c` + EXTRHEAD repack + optional TBC passthrough).
#[tauri::command]
pub fn apply_hdd_capacity_patch(
    input_path: Option<String>,
    output_path: Option<String>,
    mode: String,
    target_gb: Option<u32>,
    passthrough_mode: Option<String>,
) -> IpcResult<panadiga_core::hdd::MainCapacityPatchReport> {
    let in_str = resolve_default_main_capacity_path(input_path);
    let in_p = crate::commands::frm_pack::resolve_safe_read_path(&in_str)?;
    let out_p = match output_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => crate::commands::frm_pack::resolve_write_path(raw)?,
        None => {
            let def =
                panadiga_core::hdd::default_capacity_patched_output_path(&in_p, &mode, target_gb);
            crate::commands::frm_pack::resolve_write_path(&def.to_string_lossy())?
        }
    };
    panadiga_core::hdd::patch_main_hdd_capacity_with_passthrough(
        &in_p,
        &out_p,
        &mode,
        target_gb,
        passthrough_mode.as_deref(),
    )
    .map_err(PanadigaIpcError::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hdd_capacity_patch_rejects_path_traversal_and_system_writes() {
        assert!(
            apply_hdd_capacity_patch(
                Some("firmware_and_images/MAIN3410PQ.bin".into()),
                Some("../escape_capacity.bin".into()),
                "dynamic".into(),
                None,
                None,
            )
            .is_err()
        );

        assert!(inspect_hdd_capacity_patch(Some("../secret.bin".into())).is_err());
        assert!(inspect_hdd_capacity_patch(Some(r"\\.\PhysicalDrive0".into())).is_err());
    }
}
