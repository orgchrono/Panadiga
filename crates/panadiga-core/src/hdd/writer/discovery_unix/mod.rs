//! Linux & macOS storage enumeration, mountpoint resolution, and safe unmounting.

#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

mod lsblk;

#[cfg(any(target_os = "linux", target_os = "macos"))]
use anyhow::Context;
#[cfg(any(target_os = "linux", target_os = "macos", test))]
use anyhow::{Result, bail};
#[cfg(any(target_os = "linux", test))]
use std::collections::HashSet;
#[cfg(any(target_os = "linux", target_os = "macos"))]
use std::fs;
#[cfg(any(target_os = "linux", target_os = "macos"))]
use std::process::Command;

#[cfg(any(target_os = "linux", target_os = "macos"))]
use super::types::PhysicalDriveInfo;
#[cfg(target_os = "macos")]
use super::types::classify_drive_role;

#[cfg(all(target_os = "linux", test))]
pub(crate) use lsblk::list_linux_sys_block_fallback;
#[cfg(any(target_os = "linux", test))]
pub(crate) use lsblk::parse_lsblk_blockdevices_json;

const CRITICAL_UNIX_MOUNTS: &[&str] = &["/", "/boot", "/boot/efi", "/usr", "/var", "/home"];

pub(crate) fn parse_proc_mounts_entries(proc_mounts: &str) -> Vec<(String, String, String)> {
    proc_mounts
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let unescape = |s: &str| s.replace(r"\040", " ").replace(r"\011", "\t");
            let src = unescape(parts.next()?);
            let target = unescape(parts.next()?);
            let fstype = parts.next().unwrap_or("").to_string();
            Some((src, target, fstype))
        })
        .collect()
}

pub(crate) fn parent_block_name_from_dev(dev_or_name: &str) -> String {
    let base = dev_or_name.trim().rsplit('/').next().unwrap_or("");
    for prefix in ["nvme", "mmcblk", "loop", "nbd"] {
        if base.starts_with(prefix)
            && let Some(pos) = base.rfind('p')
        {
            let suffix = &base[pos + 1..];
            if !suffix.is_empty() && suffix.chars().all(|c| c.is_ascii_digit()) {
                return base[..pos].to_string();
            }
        }
    }
    base.trim_end_matches(|c: char| c.is_ascii_digit())
        .to_string()
}

pub(crate) fn is_critical_os_mount(mount_point: &str) -> bool {
    let trimmed = mount_point.trim();
    CRITICAL_UNIX_MOUNTS.contains(&trimmed) || trimmed.eq_ignore_ascii_case("[SWAP]")
}

fn is_virtual_block_source(src: &str) -> bool {
    src.starts_with("/dev/mapper/") || src.starts_with("/dev/dm-") || src.starts_with("/dev/md")
}

fn push_parent_block_dev(src: &str, disks: &mut Vec<String>) {
    let parent = parent_block_name_from_dev(src);
    if !parent.is_empty() {
        let full = format!("/dev/{parent}");
        if !disks.contains(&full) {
            disks.push(full);
        }
    }
}

pub(crate) fn parse_proc_swaps_disks(proc_swaps: &str) -> Vec<String> {
    let mut disks = Vec::new();
    for line in proc_swaps.lines() {
        let Some(src) = line.split_whitespace().next() else {
            continue;
        };
        if src.starts_with("/dev/") && !is_virtual_block_source(src) {
            push_parent_block_dev(src, &mut disks);
        }
    }
    disks
}

pub(crate) fn find_linux_os_root_disks(mounts: &[(String, String, String)]) -> Vec<String> {
    let mut disks = Vec::new();
    for (src, target, _) in mounts {
        if is_critical_os_mount(target) && src.starts_with("/dev/") {
            push_parent_block_dev(src, &mut disks);
        }
    }
    disks
}

pub(crate) fn resolve_mountpoint_device_in_mounts(
    mount_target: &str,
    mounts: &[(String, String, String)],
) -> Option<String> {
    let trimmed = mount_target.trim().trim_end_matches('/');
    let norm = if trimmed.is_empty() { "/" } else { trimmed };
    mounts
        .iter()
        .find(|(src, target, _)| {
            src.starts_with("/dev/")
                && (target.trim_end_matches('/') == norm || (target == "/" && norm == "/"))
        })
        .map(|(src, _, _)| src.clone())
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn resolve_sys_block_slaves_recursive<F>(
    dev_name: &str,
    read_slaves: &F,
) -> Option<Vec<String>>
where
    F: Fn(&str) -> Option<Vec<String>>,
{
    fn walk<F>(
        node: &str,
        read_slaves: &F,
        visited: &mut HashSet<String>,
        depth: usize,
        out: &mut Vec<String>,
    ) -> Option<()>
    where
        F: Fn(&str) -> Option<Vec<String>>,
    {
        const MAX_SLAVE_DEPTH: usize = 16;
        let clean = node.trim().rsplit('/').next().unwrap_or("");
        if clean.is_empty() {
            return None;
        }
        if !clean.starts_with("dm-") && !clean.starts_with("md") {
            let parent = parent_block_name_from_dev(clean);
            if parent.is_empty() {
                return None;
            }
            let full = format!("/dev/{parent}");
            if !out.contains(&full) {
                out.push(full);
            }
            return Some(());
        }
        if depth >= MAX_SLAVE_DEPTH || !visited.insert(clean.to_string()) {
            return None;
        }
        let slaves = read_slaves(clean)?;
        if slaves.is_empty() {
            return None;
        }
        for slave in slaves {
            walk(&slave, read_slaves, visited, depth + 1, out)?;
        }
        Some(())
    }

    let mut visited = HashSet::new();
    let mut out = Vec::new();
    walk(dev_name, read_slaves, &mut visited, 0, &mut out)?;
    (!out.is_empty()).then_some(out)
}

#[cfg(target_os = "linux")]
fn append_virtual_dev_slaves_linux(src: &str, os_disks: &mut Vec<String>) -> Option<()> {
    if !is_virtual_block_source(src) {
        return Some(());
    }
    let dev_name = if src.starts_with("/dev/mapper/") {
        fs::canonicalize(src)
            .ok()?
            .file_name()?
            .to_str()?
            .to_string()
    } else {
        src.trim().rsplit('/').next()?.to_string()
    };
    let resolved = resolve_sys_block_slaves_recursive(&dev_name, &|node| {
        let rd = fs::read_dir(format!("/sys/block/{node}/slaves")).ok()?;
        Some(
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect(),
        )
    })?;
    for full in resolved {
        if !os_disks.contains(&full) {
            os_disks.push(full);
        }
    }
    Some(())
}

#[cfg(target_os = "linux")]
pub(crate) fn detect_linux_host_os_disks() -> Option<Vec<String>> {
    let mounts = fs::read_to_string("/proc/mounts")
        .map(|txt| parse_proc_mounts_entries(&txt))
        .unwrap_or_default();
    let mut os_disks = find_linux_os_root_disks(&mounts);
    for (src, target, _) in mounts {
        if is_critical_os_mount(&target) {
            append_virtual_dev_slaves_linux(&src, &mut os_disks)?;
        }
    }
    if let Ok(swaps_txt) = fs::read_to_string("/proc/swaps") {
        for disk in parse_proc_swaps_disks(&swaps_txt) {
            if !os_disks.contains(&disk) {
                os_disks.push(disk);
            }
        }
        for line in swaps_txt.lines() {
            if let Some(src) = line.split_whitespace().next() {
                append_virtual_dev_slaves_linux(src, &mut os_disks)?;
            }
        }
    }
    (!os_disks.is_empty()).then_some(os_disks)
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn detect_linux_host_os_disks() -> Option<Vec<String>> {
    None
}

#[cfg(target_os = "linux")]
pub(crate) fn resolve_mount_point_to_block_device(mount_target: &str) -> Option<String> {
    let mounts = fs::read_to_string("/proc/mounts")
        .map(|txt| parse_proc_mounts_entries(&txt))
        .unwrap_or_default();
    resolve_mountpoint_device_in_mounts(mount_target, &mounts)
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn resolve_mount_point_to_block_device(_mount_target: &str) -> Option<String> {
    None
}

#[cfg(target_os = "linux")]
pub(crate) fn list_linux_drives() -> Vec<PhysicalDriveInfo> {
    let os_disks = detect_linux_host_os_disks().unwrap_or_default();
    if let Ok(out) = Command::new("lsblk")
        .args([
            "-J",
            "-b",
            "-p",
            "-o",
            "NAME,KNAME,PATH,MODEL,VENDOR,SIZE,TYPE,TRAN,RM,RO,MOUNTPOINT,MOUNTPOINTS,LABEL,FSTYPE",
        ])
        .output()
        && out.status.success()
    {
        let parsed =
            parse_lsblk_blockdevices_json(&String::from_utf8_lossy(&out.stdout), &os_disks);
        if !parsed.is_empty() {
            return parsed;
        }
    }
    lsblk::list_linux_sys_block_fallback(&os_disks)
}

#[cfg(any(target_os = "macos", test))]
pub(crate) fn parse_macos_diskutil_info_is_system(info_text: &str) -> bool {
    let mut internal = false;
    let mut os_mount = false;
    let mut apfs_physical_store = false;
    for raw_line in info_text.lines() {
        let trimmed = raw_line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("internal:") {
            if lower.contains("yes") {
                internal = true;
            }
        } else if lower.starts_with("virtual:") {
            if lower.contains("yes") {
                os_mount = true;
            }
        } else if lower.starts_with("mount point:") {
            let mp = trimmed["mount point:".len()..].trim();
            if mp == "/"
                || mp == "/System/Volumes/Data"
                || mp.starts_with("/System/")
                || mp.starts_with("/private/var")
            {
                os_mount = true;
            }
        } else if lower.starts_with("apfs physical store")
            || lower.starts_with("os volume")
            || (lower.starts_with("fusion drive:") && lower.contains("yes"))
        {
            apfs_physical_store = true;
        }
    }
    internal || os_mount || apfs_physical_store
}

#[cfg(any(target_os = "macos", test))]
pub(crate) fn extract_macos_whole_disk_indices(names: &[&str]) -> Vec<u32> {
    let mut indices: Vec<u32> = names
        .iter()
        .filter_map(|raw| {
            let suffix = raw.trim().strip_prefix("disk")?;
            if suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            suffix.parse::<u32>().ok()
        })
        .collect();
    indices.sort_unstable();
    indices.dedup();
    indices
}

#[cfg(target_os = "macos")]
pub(crate) fn list_macos_drives() -> Vec<PhysicalDriveInfo> {
    let mut drives = Vec::new();
    let indices = match fs::read_dir("/dev") {
        Ok(rd) => {
            let names: Vec<String> = rd
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            let refs: Vec<&str> = names.iter().map(String::as_str).collect();
            extract_macos_whole_disk_indices(&refs)
        }
        Err(_) => (0..16).collect(),
    };
    for idx in indices {
        let dev_path = format!("/dev/disk{idx}");
        if std::path::Path::new(&dev_path).exists() {
            let diskutil_out = Command::new("diskutil").args(["info", &dev_path]).output();
            let (verified_info, parsed_sys) = match diskutil_out {
                Ok(out) if out.status.success() => {
                    let txt = String::from_utf8_lossy(&out.stdout);
                    if txt.trim().is_empty() {
                        (false, true)
                    } else {
                        (true, parse_macos_diskutil_info_is_system(&txt))
                    }
                }
                _ => (false, true),
            };
            let is_system = idx <= 1 || parsed_sys;
            let safe_to_write = verified_info && !is_system;
            drives.push(PhysicalDriveInfo {
                device_path: dev_path.clone(),
                display_name: format!("macOS Disk {idx} ({dev_path})"),
                size_bytes: 0,
                size_gb: 0.0,
                is_system_drive: is_system,
                safe_to_write,
                lockout_reason: if is_system {
                    Some(format!("LOCKED: macOS System Disk ({dev_path})"))
                } else if !verified_info {
                    Some(format!(
                        "LOCKED: macOS diskutil info unavailable ({dev_path})"
                    ))
                } else {
                    None
                },
                drive_role: classify_drive_role(&dev_path, "DISK", "", idx > 1, 0, is_system),
                bus_type: "DISK".to_string(),
                removable: idx > 1,
                is_mounted: false,
                mount_points: Vec::new(),
                partitions: Vec::new(),
            });
        }
    }
    drives
}

#[cfg(target_os = "linux")]
pub(crate) fn unmount_unix_partitions(device_path: &str) -> Result<Vec<String>> {
    let Some(os_disks) = detect_linux_host_os_disks() else {
        bail!("FATAL SAFETY INVARIANT VIOLATION: Failed to detect host OS disks before unmount.");
    };
    if os_disks.iter().any(|d| d == device_path) {
        bail!("Refusing to unmount host OS drive '{}'.", device_path);
    }
    let target_parent = parent_block_name_from_dev(device_path);
    let mounts = fs::read_to_string("/proc/mounts")
        .map(|txt| parse_proc_mounts_entries(&txt))
        .unwrap_or_default();
    let mut unmounted = Vec::new();
    for (src, target, _) in mounts {
        if src == device_path || parent_block_name_from_dev(&src) == target_parent {
            if is_critical_os_mount(&target) {
                bail!("Refusing to unmount critical OS mount '{target}' on '{src}'.");
            }
            let udisks_ok = Command::new("udisksctl")
                .args(["unmount", "-b", &src, "--no-user-interaction"])
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if !udisks_ok {
                let out = Command::new("umount")
                    .arg(&src)
                    .output()
                    .with_context(|| format!("Failed executing umount for {src}"))?;
                if !out.status.success() {
                    bail!(
                        "Failed unmounting '{}' ({}): {}",
                        src,
                        target,
                        String::from_utf8_lossy(&out.stderr).trim()
                    );
                }
            }
            unmounted.push(format!("{src} ({target})"));
        }
    }
    Ok(unmounted)
}

#[cfg(any(target_os = "macos", test))]
pub(crate) fn should_run_macos_diskutil(device_path: &str) -> Result<bool> {
    if super::block_ops::is_unconditional_os_boot_disk(device_path) {
        bail!("Refusing to unmount macOS system OS disk '{device_path}'.");
    }
    let lower = device_path.trim().to_ascii_lowercase();
    Ok(lower.starts_with("/dev/disk") || lower.starts_with("/dev/rdisk"))
}

#[cfg(target_os = "macos")]
pub(crate) fn unmount_unix_partitions(device_path: &str) -> Result<Vec<String>> {
    if !should_run_macos_diskutil(device_path)? {
        return Ok(Vec::new());
    }
    let out = Command::new("diskutil")
        .args(["unmountDisk", device_path])
        .output()
        .with_context(|| format!("Failed running diskutil unmountDisk {device_path}"))?;
    if !out.status.success() {
        bail!(
            "diskutil unmountDisk failed on {}: {}",
            device_path,
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(vec![device_path.to_string()])
}
