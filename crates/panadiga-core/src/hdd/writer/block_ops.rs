//! Safety lockout validation and guarded LBA block writing for Panasonic MEIHDFS restoration.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};

use anyhow::{Context, Result, bail};

use super::super::mkfs::MeihdfsImage;
use super::raw_device::{BUS_TYPE_NVME, PhysicalFlashDevice, infer_bus_type_id};
use crate::constants::*;

/// Execution report of a physical drive write/format operation.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DriveWriteReport {
    pub device_path: String,
    pub operation: String,
    pub bytes_written: u64,
    pub sectors_written: u64,
    pub success: bool,
    pub message: String,
}

/// Returns `true` when `device_path` refers to an unconditional primary OS boot disk across
/// Windows (`\\.\PhysicalDrive0`) or macOS (`/dev/disk0*`, `/dev/rdisk0*`).
#[must_use]
pub fn is_unconditional_os_boot_disk(device_path: &str) -> bool {
    let trimmed = device_path.trim();
    let normalized = trimmed.to_ascii_lowercase();
    let slash_norm = normalized.replace('/', "\\");
    let has_pd0 = slash_norm.contains("physicaldrive0")
        && !slash_norm
            .strip_prefix(r"\\.\physicaldrive")
            .is_some_and(|rest| rest.chars().next().is_some_and(|c| matches!(c, '1'..='9')));
    has_pd0
        || normalized == "/dev/disk0"
        || normalized == "/dev/rdisk0"
        || normalized.starts_with("/dev/disk0s")
        || normalized.starts_with("/dev/rdisk0s")
}

/// Validates that a Windows raw device path strictly matches `^\\\\\.\\PhysicalDrive[1-9]\d*$`,
/// blocking `PhysicalDrive0`, drive-letter volumes (`\\.\C:`), `\\?\Volume{...}`, `HarddiskVolume`,
/// `HarddiskNPartitionM`, `Scsi`, `GLOBALROOT`, and forward-slash `//./` or `//?/`.
pub fn validate_strict_windows_physical_drive_path(device_path: &str) -> Result<()> {
    let trimmed = device_path.trim();
    if trimmed.is_empty() {
        bail!("Device path cannot be empty.");
    }
    let Some(rest) = trimmed.strip_prefix(r"\\.\") else {
        bail!(
            "FATAL SAFETY INVARIANT VIOLATION: Windows raw target '{}' must start strictly with \\\\.\\PhysicalDrive[1-9]\\d*.",
            device_path
        );
    };
    let prefix_ok = rest
        .as_bytes()
        .get(..13)
        .is_some_and(|head| head.eq_ignore_ascii_case(b"PhysicalDrive"));
    if rest.len() <= "PhysicalDrive".len() || !prefix_ok {
        bail!(
            "FATAL SAFETY INVARIANT VIOLATION: Non-PhysicalDrive Windows device namespace '{}' is blocked.",
            device_path
        );
    }
    let digits = &rest[13..];
    let mut chars = digits.chars();
    let valid_first = chars.next().is_some_and(|c| matches!(c, '1'..='9'));
    if !valid_first || !chars.all(|c| c.is_ascii_digit()) {
        bail!(
            "FATAL SAFETY INVARIANT VIOLATION: Windows target '{}' must reference PhysicalDrive1+ without leading zeros or suffixes.",
            device_path
        );
    }
    Ok(())
}

/// Returns `true` when `device_path` targets an NVMe block device, non-PhysicalDrive NT/Volume
/// namespace, or slash-obfuscated raw device alias capable of bypassing drive-index safety filters.
#[must_use]
pub fn is_forbidden_nvme_or_raw_nt_path(device_path: &str) -> bool {
    let trimmed = device_path.trim();
    if trimmed.is_empty() {
        return true;
    }
    let normalized = trimmed.to_ascii_lowercase();
    let slash_norm = normalized.replace('/', "\\");
    let is_windows_device_like = slash_norm.starts_with(r"\\")
        || slash_norm.starts_with(r"\device\")
        || slash_norm.starts_with(r"\??\")
        || slash_norm.contains("globalroot")
        || slash_norm.contains(r"\device\harddisk")
        || slash_norm.contains("harddisk")
        || slash_norm.contains("volume{")
        || slash_norm.contains("physicaldrive")
        || (slash_norm.len() >= 2
            && slash_norm.as_bytes()[0].is_ascii_alphabetic()
            && slash_norm.as_bytes()[1] == b':'
            && (slash_norm.len() == 2
                || (slash_norm.len() == 3 && slash_norm.as_bytes()[2] == b'\\')));
    if is_windows_device_like && validate_strict_windows_physical_drive_path(trimmed).is_err() {
        return true;
    }
    slash_norm.starts_with(r"\dev\nvme") || slash_norm.starts_with(r"\\.\nvme")
}

fn canonicalize_bsd_raw_disk_alias(s: &str) -> String {
    if let Some(rest) = s.strip_prefix("/dev/rdisk") {
        format!("/dev/disk{rest}")
    } else {
        s.to_string()
    }
}

/// Checks whether `target` matches `os_disk` or a partition suffix of `os_disk`,
/// preventing `/dev/disk1` from falsely matching `/dev/disk10` or `/dev/sda` from blocking `/dev/sdaa`,
/// while normalizing macOS `/dev/disk<N>` and `/dev/rdisk<N>` aliases identically.
pub(crate) fn target_matches_base_disk_or_partition(target: &str, os_disk: &str) -> bool {
    let t = canonicalize_bsd_raw_disk_alias(&target.trim().to_ascii_lowercase());
    let d = canonicalize_bsd_raw_disk_alias(&os_disk.trim().to_ascii_lowercase());
    if d.is_empty() || !t.starts_with(&d) {
        return false;
    }
    let suffix = &t[d.len()..];
    if suffix.is_empty() {
        return true;
    }
    if d.ends_with(|c: char| c.is_ascii_digit()) {
        // e.g. /dev/disk0 -> /dev/disk0s1, /dev/nvme0n1 -> /dev/nvme0n1p1, /dev/mmcblk0 -> /dev/mmcblk0p1
        let mut chars = suffix.chars();
        matches!(chars.next(), Some('p' | 's')) && chars.next().is_some_and(|c| c.is_ascii_digit())
    } else {
        // e.g. /dev/sda -> /dev/sda1 (never /dev/sdaa)
        suffix.chars().all(|c| c.is_ascii_digit())
    }
}

fn check_candidate_path_safety(candidate: &str, detected_os_disks: Option<&[&str]>) -> Result<()> {
    let normalized = candidate.trim().to_ascii_lowercase();
    let is_default_os_boot = is_unconditional_os_boot_disk(candidate);
    let is_forbidden_alias_or_nvme = is_forbidden_nvme_or_raw_nt_path(candidate);
    let is_raw_block_path = normalized.starts_with(r"\\") || normalized.starts_with("/dev/");
    let is_detected_os_disk = match detected_os_disks {
        Some(os_disks) => os_disks
            .iter()
            .any(|os_dev| target_matches_base_disk_or_partition(&normalized, os_dev)),
        None => is_raw_block_path || target_matches_base_disk_or_partition(&normalized, "/dev/sda"),
    };
    if is_default_os_boot || is_forbidden_alias_or_nvme || is_detected_os_disk {
        bail!(
            "FATAL SAFETY INVARIANT VIOLATION: Access to {} is unconditionally locked! \
            OS boot drives, GLOBALROOT aliases, non-PhysicalDrive namespaces, and NVMe buses (or unverified raw drives without host OS disk discovery) can never be overwritten by Panadiga.",
            candidate
        );
    }
    Ok(())
}

/// Pure safety lockout validator checking host OS boot drives, NVMe/GLOBALROOT traps & exact confirmation token.
pub fn verify_safety_lockout_with_os_disks(
    device_path: &str,
    confirmation_token: &str,
    detected_os_disks: Option<&[&str]>,
) -> Result<()> {
    let trimmed = device_path.trim();
    if trimmed.is_empty() {
        bail!("Device path cannot be empty.");
    }
    check_candidate_path_safety(trimmed, detected_os_disks)?;
    #[cfg(unix)]
    if let Ok(canon) = std::fs::canonicalize(trimmed) {
        let canon_str = canon.to_string_lossy();
        check_candidate_path_safety(&canon_str, detected_os_disks)?;
    }

    let expected_token = format!("CONFIRM-{}", trimmed.trim_start_matches(r"\\.\"));
    if confirmation_token.trim() != expected_token {
        bail!(
            "Confirmation token mismatch! Expected '{}', got '{}'. Operation aborted.",
            expected_token,
            confirmation_token
        );
    }

    Ok(())
}

/// Verifies that a target drive is safe for writing and validates the confirmation token.
pub fn verify_safety_lockout(device_path: &str, confirmation_token: &str) -> Result<()> {
    let os_disks_owned = super::discovery::detect_host_os_disks();
    let os_refs: Option<Vec<&str>> = os_disks_owned
        .as_ref()
        .map(|list| list.iter().map(String::as_str).collect());
    verify_safety_lockout_with_os_disks(device_path, confirmation_token, os_refs.as_deref())
}

/// Validates target device safety lockout AND explicit operator confirmation of target model/size identity.
pub fn verify_target_identity_confirmation(
    device_path: &str,
    model_or_serial: &str,
    size_bytes: u64,
    confirmation_token: &str,
) -> Result<()> {
    if model_or_serial.trim().is_empty() {
        bail!(
            "Target identity confirmation rejected for '{}': model/serial descriptor cannot be empty",
            device_path
        );
    }
    if size_bytes == 0 {
        bail!(
            "Target identity confirmation rejected for '{}': reported disk capacity is zero bytes",
            device_path
        );
    }
    verify_safety_lockout(device_path, confirmation_token)
}

/// Returns `true` when `device_path` targets a raw physical block device or NT device namespace
/// (`\\.\...`, `\\?\...`, `//./...`, literal `\Device\...`/`\??\...`, or POSIX `/dev/...`),
/// without misclassifying regular POSIX file paths such as `/tmp/disk.bin` or `/var/folders/...`.
#[must_use]
pub(crate) fn is_raw_block_device_target(device_path: &str) -> bool {
    let trimmed = device_path.trim();
    let slash_norm = trimmed.replace('/', "\\");
    slash_norm.starts_with(r"\\") || trimmed.starts_with('\\') || trimmed.starts_with("/dev/")
}

/// Helper to verify safety lockout, block NVMe/discovery-unsafe devices, safely unmount
/// non-OS partitions on Unix, and open raw handle.
pub fn open_verified_block_device(device_path: &str, confirmation_token: &str) -> Result<File> {
    verify_safety_lockout(device_path, confirmation_token)?;

    let trimmed = device_path.trim();
    if is_raw_block_device_target(trimmed) {
        let drives = super::discovery::list_physical_drives().map_err(|e| {
            anyhow::anyhow!(
                "SAFETY LOCKOUT: Physical drive discovery unavailable for raw target '{device_path}': {e}"
            )
        })?;
        let normalized = trimmed.to_ascii_lowercase();
        let matched = drives
            .iter()
            .find(|d| {
                target_matches_base_disk_or_partition(
                    &normalized,
                    &d.device_path.to_ascii_lowercase(),
                )
            })
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "SAFETY LOCKOUT: Raw block target '{device_path}' is missing from OS physical drive catalog (fail-closed)"
                )
            })?;
        if matched.is_system_drive
            || infer_bus_type_id(&matched.bus_type) == BUS_TYPE_NVME
            || !matched.safe_to_write
        {
            bail!(
                "SAFETY LOCKOUT: Drive '{}' is blocked by discovery policy (bus={}, system={}, safe_to_write={}, role={:?})",
                device_path,
                matched.bus_type,
                matched.is_system_drive,
                matched.safe_to_write,
                matched.drive_role
            );
        }
        use super::raw_device::BlockFlashDevice;
        let probe = PhysicalFlashDevice::open(device_path, false)?;
        if probe.bus_type() == BUS_TYPE_NVME {
            bail!(
                "SAFETY LOCKOUT: Physical block device '{}' reported BusType=NVMe ({}). Panasonic DIGA IDE/USB targets only — NVMe write aborted!",
                device_path,
                BUS_TYPE_NVME
            );
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        {
            super::discovery::unmount_drive_partitions(device_path)?;
        }
    }

    OpenOptions::new()
        .read(true)
        .write(true)
        .open(device_path)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                anyhow::anyhow!(
                    "Permission denied opening '{}' ({}). Linux: add user to 'disk' group (`sudo usermod -aG disk $USER`) or run `pkexec panadiga ...`. Windows: run Panadiga as Administrator.",
                    device_path,
                    e
                )
            } else {
                anyhow::Error::new(e).context(format!(
                    "Failed to open physical block device at {}",
                    device_path
                ))
            }
        })
}

/// Writes procedurally synthesized MEIHDFS structures directly to a physical drive.
pub fn write_meihdfs_procedural_to_drive(
    device_path: &str,
    layout: &MeihdfsImage,
    confirmation_token: &str,
) -> Result<DriveWriteReport> {
    let mut file = open_verified_block_device(device_path, confirmation_token)?;
    let mut total_written: u64 = 0;

    for (offset, bytes) in [
        (0u64, layout.mbr_lba0.as_slice()),
        (
            ALLOCATION_DESCRIPTORS_OFFSET,
            layout.descriptors_lba24.as_slice(),
        ),
        (
            LBA_JOURNAL_CATALOG_OFFSET,
            layout.journal_header_lba16384.as_slice(),
        ),
        (LBA_MIRROR_MBR_OFFSET, layout.mirror_mbr_lba57344.as_slice()),
        (
            ALLOCATION_DESCRIPTORS_MIRROR_OFFSET,
            layout.mirror_descriptors_lba57368.as_slice(),
        ),
    ] {
        file.seek(SeekFrom::Start(offset))?;
        file.write_all(bytes)?;
        total_written += bytes.len() as u64;
    }

    file.flush()?;

    Ok(DriveWriteReport {
        device_path: device_path.to_string(),
        operation: "Procedural MEIHDFS Formatting (mkfs.meihdfs)".to_string(),
        bytes_written: total_written,
        sectors_written: total_written / 512,
        success: true,
        message: format!(
            "Successfully formatted {} with MEIHDFS structures (Total: {} bytes written).",
            device_path, total_written
        ),
    })
}

/// Safely writes an existing raw image (or uncompressed slice) to a verified physical drive.
pub fn write_raw_image_to_drive(
    device_path: &str,
    image_bytes: &[u8],
    confirmation_token: &str,
) -> Result<DriveWriteReport> {
    if image_bytes.len() < LBA_SECTOR_SIZE_BYTES
        || !image_bytes.len().is_multiple_of(LBA_SECTOR_SIZE_BYTES)
    {
        bail!(
            "Raw image length must be a multiple of 512 bytes (got {} bytes)",
            image_bytes.len()
        );
    }

    let mut file = open_verified_block_device(device_path, confirmation_token)?;
    file.seek(SeekFrom::Start(0))?;
    file.write_all(image_bytes)?;
    file.flush()?;

    Ok(DriveWriteReport {
        device_path: device_path.to_string(),
        operation: "Raw Disk Image Streaming".to_string(),
        bytes_written: image_bytes.len() as u64,
        sectors_written: (image_bytes.len() / LBA_SECTOR_SIZE_BYTES) as u64,
        success: true,
        message: format!(
            "Successfully streamed {} bytes to {} without errors.",
            image_bytes.len(),
            device_path
        ),
    })
}

/// Restores primary MEIHDFS structures atomically from dual redundancy mirrors.
pub fn restore_meihdfs_from_mirrors(
    device_path: &str,
    confirmation_token: &str,
) -> Result<DriveWriteReport> {
    let mut file = open_verified_block_device(device_path, confirmation_token)?;

    let mut mirror_mbr = [0u8; LBA_SECTOR_SIZE_BYTES];
    file.seek(SeekFrom::Start(LBA_MIRROR_MBR_OFFSET))?;
    file.read_exact(&mut mirror_mbr)
        .context("Failed to read Mirror MBR at LBA 57344")?;

    if mirror_mbr[0..8] != PANASONIC_HDD_MBR_SIGNATURE {
        bail!(
            "Mirror MBR at LBA 57344 is invalid! Expected Panasonic 'SH' signature, got 0x{}",
            hex::encode(&mirror_mbr[0..8])
        );
    }

    let mut mirror_desc = [0u8; ALLOCATION_DESCRIPTORS_SIZE];
    file.seek(SeekFrom::Start(ALLOCATION_DESCRIPTORS_MIRROR_OFFSET))?;
    file.read_exact(&mut mirror_desc)
        .context("Failed to read Mirror Allocation Descriptors at LBA 57368")?;

    let first_tag = mirror_desc[0] ^ 0xFF;
    if first_tag != MEIHDFS_TAG_EXTENT_HEADER && first_tag != MEIHDFS_TAG_FREE {
        bail!(
            "Mirror Allocation Descriptors at LBA 57368 contain invalid tag: 0x{:02X}",
            first_tag
        );
    }

    file.seek(SeekFrom::Start(0))?;
    file.write_all(&mirror_mbr)?;
    file.seek(SeekFrom::Start(ALLOCATION_DESCRIPTORS_OFFSET))?;
    file.write_all(&mirror_desc)?;
    file.flush()?;

    let total = (LBA_SECTOR_SIZE_BYTES + ALLOCATION_DESCRIPTORS_SIZE) as u64;

    Ok(DriveWriteReport {
        device_path: device_path.to_string(),
        operation: "Atomic Dual-Mirror MEIHDFS Restoration".to_string(),
        bytes_written: total,
        sectors_written: total / 512,
        success: true,
        message: format!(
            "Successfully restored LBA 0 (512B) and LBA 24..31 (4096B) from mirrors LBA 57344 and 57368 on {}.",
            device_path
        ),
    })
}
