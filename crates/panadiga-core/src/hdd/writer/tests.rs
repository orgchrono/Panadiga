use super::block_ops::is_raw_block_device_target;
use super::discovery_unix::{
    find_linux_os_root_disks, parse_lsblk_blockdevices_json, parse_proc_mounts_entries,
    parse_proc_swaps_disks, resolve_mountpoint_device_in_mounts,
};
use super::discovery_win::parse_cim_disk_drives_json_with_sys;
use super::*;

#[test]
fn test_system_drive_lockout_blocks_physicaldrive0_and_default_sda() {
    assert!(
        verify_safety_lockout(r"\\.\PhysicalDrive0", "CONFIRM-PhysicalDrive0")
            .unwrap_err()
            .to_string()
            .contains("SAFETY INVARIANT VIOLATION")
    );
    for protected in [
        "/dev/sda",
        "/dev/sda1",
        "/dev/disk0",
        "/dev/rdisk0",
        "/dev/disk0s1",
        "/dev/rdisk0s2",
    ] {
        let token = format!("CONFIRM-{protected}");
        assert!(
            verify_safety_lockout_with_os_disks(protected, &token, None)
                .unwrap_err()
                .to_string()
                .contains("SAFETY INVARIANT VIOLATION"),
            "Expected lockout for {protected}"
        );
    }
    assert!(verify_safety_lockout_with_os_disks("/dev/disk2", "CONFIRM-/dev/disk2", None).is_err());
    assert!(
        verify_safety_lockout_with_os_disks("/dev/rdisk2", "CONFIRM-/dev/rdisk2", None).is_err()
    );
    assert!(
        verify_safety_lockout_with_os_disks(
            "/dev/disk2",
            "CONFIRM-/dev/disk2",
            Some(&["/dev/disk0", "/dev/disk1"]),
        )
        .is_ok()
    );
    assert!(
        verify_safety_lockout_with_os_disks(
            "/dev/rdisk2",
            "CONFIRM-/dev/rdisk2",
            Some(&["/dev/disk0", "/dev/disk1"]),
        )
        .is_ok()
    );
    assert!(
        verify_safety_lockout_with_os_disks(
            r"\\.\éééééééé",
            r"CONFIRM-\\.\éééééééé",
            Some(&[r"\\.\PhysicalDrive0"]),
        )
        .is_err()
    );
    assert!(super::discovery_unix::parse_macos_diskutil_info_is_system(
        "   Device Node: /dev/disk2\n   Internal: Yes\n   Mount Point: /Volumes/External\n"
    ));
    assert!(super::discovery_unix::parse_macos_diskutil_info_is_system(
        "   Device Node: /dev/disk3\n   Internal: No\n   Mount Point: /System/Volumes/Data\n"
    ));
    assert!(!super::discovery_unix::parse_macos_diskutil_info_is_system(
        "   Device Node: /dev/disk4\n   Internal: No\n   Virtual: No\n   Mount Point: /Volumes/USB\n"
    ));
}

#[test]
fn test_dynamic_os_lockout_allows_external_sda_when_os_is_nvme() {
    let os_disks = ["/dev/nvme0n1"];
    assert!(
        verify_safety_lockout_with_os_disks(
            "/dev/nvme0n1",
            "CONFIRM-/dev/nvme0n1",
            Some(&os_disks)
        )
        .is_err()
    );
    assert!(
        verify_safety_lockout_with_os_disks("/dev/sda", "CONFIRM-/dev/sda", Some(&os_disks))
            .is_ok()
    );
    // Sibling disk names must never be falsely locked out by prefix collision
    assert!(
        verify_safety_lockout_with_os_disks(
            "/dev/disk10",
            "CONFIRM-/dev/disk10",
            Some(&["/dev/disk1"])
        )
        .is_ok()
    );
    assert!(
        verify_safety_lockout_with_os_disks(
            "/dev/disk1s1",
            "CONFIRM-/dev/disk1s1",
            Some(&["/dev/disk1"])
        )
        .is_err()
    );
    assert!(
        verify_safety_lockout_with_os_disks("/dev/sdaa", "CONFIRM-/dev/sdaa", Some(&["/dev/sda"]))
            .is_ok()
    );
}

#[test]
fn test_token_and_restore_safety_guards() {
    let fixed_os = [r"\\.\PhysicalDrive0"];
    assert!(
        verify_safety_lockout_with_os_disks(r"\\.\PhysicalDrive1", "WRONG", Some(&fixed_os))
            .unwrap_err()
            .to_string()
            .contains("token mismatch")
    );
    assert!(
        verify_safety_lockout_with_os_disks(
            r"\\.\PhysicalDrive2",
            "CONFIRM-PhysicalDrive2",
            Some(&fixed_os),
        )
        .is_ok()
    );
    assert!(verify_safety_lockout(r"\\.\PhysicalDrive0", "CONFIRM-PhysicalDrive0").is_err());
    assert!(restore_meihdfs_from_mirrors(r"\\.\PhysicalDrive0", "CONFIRM-PhysicalDrive0").is_err());
    assert!(
        verify_target_identity_confirmation(
            r"\\.\PhysicalDrive2",
            "",
            250_000_000_000,
            "CONFIRM-PhysicalDrive2"
        )
        .is_err()
    );
    assert!(
        verify_target_identity_confirmation(
            r"\\.\PhysicalDrive2",
            "Hitachi HDT722525DLAT80",
            0,
            "CONFIRM-PhysicalDrive2"
        )
        .is_err()
    );
}

#[test]
fn test_windows_sata_os_efi_msr_pagefile_lockout_blocks_secondary_disks() {
    let json = r#"[
        {"Index":0,"Model":"Data Archive SATA","Size":2000398934016,"InterfaceType":"SATA","IsSystem":false,"IsBoot":false,"HasPagefile":false,"GptTypes":[],"Partitions":[{"DriveLetter":"E:"}]},
        {"Index":1,"Model":"Windows OS SATA","Size":500105249280,"InterfaceType":"SATA","IsSystem":true,"IsBoot":true,"HasPagefile":false,"GptTypes":["{c12a7328-f81f-11d2-ba4b-00a0c93ec93b}"],"Partitions":[{"DriveLetter":"C:","GptType":"{ebd0a0a2-b9e5-4433-87c0-68b6b72699c7}"}]},
        {"Index":2,"Model":"Swap & MSR SATA","Size":250059350016,"InterfaceType":"SATA","IsSystem":false,"IsBoot":false,"HasPagefile":true,"GptTypes":["{e3c9e316-0b5c-4db8-817d-f92df00215ae}"],"Partitions":[{"DriveLetter":"D:"}]},
        {"Index":3,"Model":"PANASONIC TARGET IDE","Size":250059350016,"InterfaceType":"USB","IsSystem":false,"IsBoot":false,"HasPagefile":false,"GptTypes":[],"Partitions":[]}
    ]"#;
    let drives = parse_cim_disk_drives_json_with_sys(json, Some("C:"));
    assert_eq!(drives.len(), 4);

    // Disk 1 (SATA PhysicalDrive1) hosts Windows IsSystem/IsBoot/EFI/C:
    assert!(drives[1].is_system_drive);
    assert!(!drives[1].safe_to_write);
    assert_eq!(drives[1].drive_role, StorageMediaRole::SystemOs);

    // Disk 2 (SATA PhysicalDrive2) hosts Pagefile + MSR GPT partition
    assert!(drives[2].is_system_drive);
    assert!(!drives[2].safe_to_write);
    assert_eq!(drives[2].drive_role, StorageMediaRole::SystemOs);

    // Disk 3 (USB External 250 GB) remains selectable & writable
    assert!(!drives[3].is_system_drive);
    assert!(drives[3].safe_to_write);
    assert_eq!(drives[3].drive_role, StorageMediaRole::HardDisk);

    // Dynamic OS list blocks PhysicalDrive1 and PhysicalDrive2 while permitting PhysicalDrive3
    let protected: Vec<String> = drives
        .iter()
        .filter(|d| d.is_system_drive)
        .map(|d| d.device_path.clone())
        .collect();
    let refs: Vec<&str> = protected.iter().map(String::as_str).collect();
    assert!(
        verify_safety_lockout_with_os_disks(
            r"\\.\PhysicalDrive1",
            "CONFIRM-PhysicalDrive1",
            Some(&refs),
        )
        .is_err()
    );
    assert!(
        verify_safety_lockout_with_os_disks(
            r"\\.\PhysicalDrive2",
            "CONFIRM-PhysicalDrive2",
            Some(&refs),
        )
        .is_err()
    );
    assert!(
        verify_safety_lockout_with_os_disks(
            r"\\.\PhysicalDrive3",
            "CONFIRM-PhysicalDrive3",
            Some(&refs),
        )
        .is_ok()
    );
}

#[test]
fn test_parse_cim_and_role_separation_hdd_vs_sd() {
    let json = r#"[
        {"Index":0,"Model":"Samsung SSD 970 EVO Plus 500GB","Size":500105249280,"InterfaceType":"SCSI","Partitions":[{"DriveLetter":"C:"}]},
        {"Index":1,"Model":"Hitachi PATA HDD 250GB USB","Size":"250059350016","InterfaceType":"USB","Partitions":[{"DriveLetter":"F:"}]},
        {"Index":2,"Model":"Generic SD/MMC Card Reader","Size":2002780160,"InterfaceType":"USB","MediaType":"Removable Media","Partitions":[{"DriveLetter":"E:","VolumeName":"DIGA_SD"}]}
    ]"#;
    let drives = parse_cim_disk_drives_json_with_sys(json, Some("C:"));
    assert_eq!(drives.len(), 3);
    assert_eq!(drives[0].drive_role, StorageMediaRole::SystemOs);
    assert_eq!(drives[1].drive_role, StorageMediaRole::HardDisk);
    assert_eq!(drives[2].drive_role, StorageMediaRole::SdCard);

    let hdds = filter_drives_by_role(drives.clone(), Some(StorageMediaRole::HardDisk));
    let sds = filter_drives_by_role(drives, Some(StorageMediaRole::SdCard));
    assert_eq!(hdds.len(), 1);
    assert_eq!(hdds[0].device_path, r"\\.\PhysicalDrive1");
    assert_eq!(sds.len(), 1);
    assert_eq!(sds[0].mount_points, vec!["E:\\"]);
}

#[test]
fn test_parse_lsblk_roles_mounts_and_nvme_root() {
    let lsblk_json = r#"{
      "blockdevices": [
        {"name": "/dev/nvme0n1", "kname": "nvme0n1", "path": "/dev/nvme0n1", "model": "SN770", "size": 1000204886016, "type": "disk", "tran": "nvme", "rm": false, "children": [{"kname": "nvme0n1p2", "path": "/dev/nvme0n1p2", "size": 999000000000, "mountpoints": ["/"]}]},
        {"name": "/dev/sda", "kname": "sda", "path": "/dev/sda", "vendor": "Hitachi", "model": "HDT722525DLAT80", "size": 250059350016, "type": "disk", "tran": "usb", "rm": false, "children": [{"kname": "sda1", "path": "/dev/sda1", "size": 250050000000, "mountpoint": "/media/user/DIGA HDD"}]},
        {"name": "/dev/mmcblk0", "kname": "mmcblk0", "path": "/dev/mmcblk0", "model": "SD2GB", "size": 2002780160, "type": "disk", "tran": "", "rm": true, "children": [{"kname": "mmcblk0p1", "path": "/dev/mmcblk0p1", "size": 2000000000, "mountpoints": ["/run/media/user/PANASONIC"], "label": "PANASONIC"}]}
      ]
    }"#;
    let drives = parse_lsblk_blockdevices_json(lsblk_json, &[]);
    assert_eq!(drives[0].drive_role, StorageMediaRole::SystemOs);
    assert_eq!(drives[1].drive_role, StorageMediaRole::HardDisk);
    assert_eq!(drives[1].mount_points, vec!["/media/user/DIGA HDD"]);
    assert_eq!(drives[2].drive_role, StorageMediaRole::SdCard);
    assert_eq!(drives[2].bus_type, "MMC/SD");
}

#[test]
fn test_proc_mounts_and_invalid_cim_json() {
    let sample = "/dev/nvme0n1p2 / ext4 rw 0 0\n/dev/sda1 /media/user/DIGA\\040SD vfat rw 0 0\n";
    let mounts = parse_proc_mounts_entries(sample);
    assert_eq!(
        find_linux_os_root_disks(&mounts),
        vec!["/dev/nvme0n1".to_string()]
    );
    assert_eq!(
        resolve_mountpoint_device_in_mounts("/media/user/DIGA SD", &mounts),
        Some("/dev/sda1".to_string())
    );
    assert!(parse_cim_disk_drives_json_with_sys("", None).is_empty());

    use super::discovery_unix::should_run_macos_diskutil;
    assert!(should_run_macos_diskutil("/dev/disk0").is_err());
    assert!(should_run_macos_diskutil("/dev/rdisk0s2").is_err());
    assert!(should_run_macos_diskutil("/dev/disk2").unwrap());
    assert!(!should_run_macos_diskutil("/var/folders/tmp/disk_meihdfs.bin").unwrap());
}

#[test]
fn test_nvme_and_raw_nt_lockouts_reject_dangerous_paths() {
    let forbidden = [
        (
            r"\\?\GLOBALROOT\Device\Harddisk0\DR0",
            r"CONFIRM-\\?\GLOBALROOT\Device\Harddisk0\DR0",
        ),
        (r"\Device\Harddisk1\DR1", r"CONFIRM-\Device\Harddisk1\DR1"),
        ("/dev/nvme0n1", "CONFIRM-/dev/nvme0n1"),
        (r"\\.\nvme0", r"CONFIRM-\\.\nvme0"),
    ];
    for (dev, token) in forbidden {
        assert!(
            verify_safety_lockout_with_os_disks(dev, token, None).is_err(),
            "must block {dev}"
        );
        assert!(
            open_verified_block_device(dev, token).is_err(),
            "open_verified_block_device must block {dev}"
        );
    }
}

#[test]
fn test_strict_windows_namespace_and_macos_rdisk_lockouts() {
    let disallowed = [
        r"\\.\PhysicalDrive0",
        r"\\.\PhysicalDrive01",
        r"\\.\PhysicalDrive00",
        r"\\.\C:",
        r"\\?\Volume{00000000-0000-0000-0000-000000000000}",
        r"\\.\HarddiskVolume1",
        r"\\.\Harddisk0Partition1",
        r"\\.\Scsi0:",
        "//./PhysicalDrive1",
        "//?/GLOBALROOT/Device/Harddisk0/DR0",
    ];
    for path in disallowed {
        assert!(
            validate_strict_windows_physical_drive_path(path).is_err(),
            "strict allowlist must reject {path}"
        );
        assert!(
            is_forbidden_nvme_or_raw_nt_path(path) || is_unconditional_os_boot_disk(path),
            "lockout classifier must block {path}"
        );
        assert!(
            WindowsPhysicalFlashDevice::open(path, false).is_err(),
            "WindowsPhysicalFlashDevice::open must block {path}"
        );
    }
    assert!(validate_strict_windows_physical_drive_path(r"\\.\PhysicalDrive2").is_ok());

    // macOS rdiskN <-> diskN canonical aliasing
    let mac_os = ["/dev/disk1"];
    assert!(
        verify_safety_lockout_with_os_disks("/dev/rdisk1", "CONFIRM-/dev/rdisk1", Some(&mac_os))
            .is_err()
    );
    assert!(
        verify_safety_lockout_with_os_disks(
            "/dev/rdisk1s2",
            "CONFIRM-/dev/rdisk1s2",
            Some(&mac_os)
        )
        .is_err()
    );
    assert!(
        verify_safety_lockout_with_os_disks("/dev/rdisk10", "CONFIRM-/dev/rdisk10", Some(&mac_os))
            .is_ok()
    );
}

#[test]
fn test_recursive_linux_sys_block_slaves_and_dynamic_macos_disk_indices() {
    use super::discovery_unix::{
        extract_macos_whole_disk_indices, resolve_sys_block_slaves_recursive,
    };

    let lvm_luks = |node: &str| match node {
        "dm-1" => Some(vec!["dm-0".to_string()]),
        "dm-0" => Some(vec!["sda3".to_string()]),
        _ => None,
    };
    assert_eq!(
        resolve_sys_block_slaves_recursive("dm-1", &lvm_luks),
        Some(vec!["/dev/sda".to_string()])
    );

    let raid = |node: &str| match node {
        "md0" => Some(vec!["sda1".to_string(), "sdb1".to_string()]),
        _ => None,
    };
    assert_eq!(
        resolve_sys_block_slaves_recursive("md0", &raid),
        Some(vec!["/dev/sda".to_string(), "/dev/sdb".to_string()])
    );

    let cycle = |node: &str| match node {
        "dm-0" => Some(vec!["dm-1".to_string()]),
        "dm-1" => Some(vec!["dm-0".to_string()]),
        _ => None,
    };
    assert_eq!(resolve_sys_block_slaves_recursive("dm-0", &cycle), None);
    assert_eq!(
        resolve_sys_block_slaves_recursive("dm-0", &|_| Some(vec![])),
        None
    );

    assert_eq!(
        extract_macos_whole_disk_indices(&["disk0", "disk2s1", "disk16", "rdisk16", "disk24"]),
        vec![0, 16, 24]
    );
}

#[test]
fn test_real_wsl2_linux_kernel_lsblk_swap_ro_and_proc_mounts_lockouts() {
    // Verbatim blockdevices captured from live WSL2 Ubuntu Linux 6.18.33.2 kernel + simulated /dev/loop0 & /dev/sde USB target
    let lsblk_json = r#"{
      "blockdevices": [
        {"name": "/dev/sda", "kname": "sda", "path": "/dev/sda", "model": "Virtual Disk", "vendor": "Msft    ", "size": 374251520, "type": "disk", "tran": null, "rm": false, "ro": true, "mountpoint": null, "mountpoints": [], "label": null, "fstype": "ext4"},
        {"name": "/dev/sdb", "kname": "sdb", "path": "/dev/sdb", "model": "Virtual Disk", "vendor": "Msft    ", "size": 167149568, "type": "disk", "tran": null, "rm": false, "ro": true, "mountpoint": null, "mountpoints": [], "label": null, "fstype": "ext4"},
        {"name": "/dev/sdc", "kname": "sdc", "path": "/dev/sdc", "model": "Virtual Disk", "vendor": "Msft    ", "size": 4294971392, "type": "disk", "tran": null, "rm": false, "ro": false, "mountpoint": "[SWAP]", "mountpoints": ["[SWAP]"], "label": null, "fstype": "swap"},
        {"name": "/dev/sdd", "kname": "sdd", "path": "/dev/sdd", "model": "Virtual Disk", "vendor": "Msft    ", "size": 1099511627776, "type": "disk", "tran": null, "rm": false, "ro": false, "mountpoint": "/mnt/wslg/distro", "mountpoints": ["/snap", "/mnt/wslg/distro", "/"], "label": null, "fstype": "ext4"},
        {"name": "/dev/loop0", "kname": "loop0", "path": "/dev/loop0", "model": null, "vendor": null, "size": 77594624, "type": "loop", "tran": null, "rm": false, "ro": true, "mountpoint": "/snap/core22/100", "mountpoints": ["/snap/core22/100"], "label": null, "fstype": "squashfs"},
        {"name": "/dev/sde", "kname": "sde", "path": "/dev/sde", "model": "HDT722525DLAT80", "vendor": "Hitachi", "size": 250059350016, "type": "disk", "tran": "usb", "rm": false, "ro": false, "mountpoint": null, "mountpoints": [], "label": null, "fstype": null}
      ]
    }"#;
    let proc_swaps = "Filename\t\t\t\tType\t\tSize\t\tUsed\t\tPriority\n/dev/sdc                                partition\t4194304\t\t0\t\t-2\n";
    let proc_mounts = "/dev/sdd / ext4 rw,relatime,discard,errors=remount-ro,data=ordered 0 0\n/dev/sdd /mnt/wslg/distro ext4 ro,relatime,discard,errors=remount-ro,data=ordered 0 0\n/dev/sdd /snap ext4 rw,relatime,discard,errors=remount-ro,data=ordered 0 0\n";

    let mut os_disks = find_linux_os_root_disks(&parse_proc_mounts_entries(proc_mounts));
    assert_eq!(os_disks, vec!["/dev/sdd".to_string()]);
    let swap_disks = parse_proc_swaps_disks(proc_swaps);
    assert_eq!(swap_disks, vec!["/dev/sdc".to_string()]);
    os_disks.extend(swap_disks);

    let drives = parse_lsblk_blockdevices_json(lsblk_json, &[]);
    assert_eq!(drives.len(), 6);

    assert!(!drives[0].safe_to_write);
    assert!(
        drives[0]
            .lockout_reason
            .as_deref()
            .unwrap_or("")
            .contains("Read-only")
    );
    assert!(!drives[1].safe_to_write);
    assert!(
        drives[1]
            .lockout_reason
            .as_deref()
            .unwrap_or("")
            .contains("Read-only")
    );

    // Top-level [SWAP] disk /dev/sdc must be locked out as SystemOs
    assert!(drives[2].is_system_drive);
    assert!(!drives[2].safe_to_write);
    assert_eq!(drives[2].drive_role, StorageMediaRole::SystemOs);

    // Top-level "/" in mountpoints on /dev/sdd (without children) must lock out /dev/sdd
    assert!(drives[3].is_system_drive);
    assert!(!drives[3].safe_to_write);
    assert_eq!(drives[3].drive_role, StorageMediaRole::SystemOs);

    // Mounted loop device must never be marked writable
    assert!(!drives[4].safe_to_write);

    // External writable USB 250 GB disk remains selectable
    assert!(!drives[5].is_system_drive);
    assert!(drives[5].safe_to_write);
    assert_eq!(drives[5].drive_role, StorageMediaRole::HardDisk);
}

#[cfg(target_os = "linux")]
#[test]
fn test_live_linux_kernel_discovery_and_lockouts_readonly() {
    let os_disks = super::discovery_unix::detect_linux_host_os_disks().expect(
        "Linux kernel must report at least one OS/swap disk via /proc/mounts or /proc/swaps",
    );
    assert!(!os_disks.is_empty());

    for disk in &os_disks {
        let token = format!("CONFIRM-{disk}");
        assert!(
            verify_safety_lockout(disk, &token).is_err(),
            "Real Linux kernel OS/swap disk {disk} MUST be locked out"
        );
    }

    let root_dev = super::discovery_unix::resolve_mount_point_to_block_device("/");
    assert!(
        root_dev.as_deref().is_some_and(|s| s.starts_with("/dev/")),
        "Expected real Linux root block device for '/', got {root_dev:?}"
    );

    let drives = super::discovery_unix::list_linux_drives();
    assert!(!drives.is_empty());
    for d in &drives {
        if d.mount_points
            .iter()
            .any(|mp| super::discovery_unix::is_critical_os_mount(mp))
            || os_disks.contains(&d.device_path)
        {
            assert!(
                d.is_system_drive,
                "Expected is_system_drive on {}",
                d.device_path
            );
            assert!(
                !d.safe_to_write,
                "Expected !safe_to_write on {}",
                d.device_path
            );
        }
    }

    let fallback = super::discovery_unix::list_linux_sys_block_fallback(&os_disks);
    assert!(!fallback.is_empty());
    for d in &fallback {
        if os_disks.contains(&d.device_path) {
            assert!(
                d.is_system_drive,
                "Expected fallback is_system_drive on {}",
                d.device_path
            );
            assert!(
                !d.safe_to_write,
                "Expected fallback !safe_to_write on {}",
                d.device_path
            );
        }
    }

    eprintln!(
        "LIVE_LINUX_KERNEL_OK os_disks={:?} root_dev={:?} lsblk_drives={} sys_block_drives={}",
        os_disks,
        root_dev,
        drives.len(),
        fallback.len()
    );
}

#[test]
fn test_is_raw_block_device_target_distinguishes_posix_files_from_raw_devices() {
    for regular_path in [
        "/tmp/panadiga_test/disk_meihdfs.bin",
        "/var/folders/q2/tmp/disk_meihdfs.bin",
        r"C:\Temp\disk_meihdfs.bin",
        "./disk.bin",
    ] {
        assert!(
            !is_raw_block_device_target(regular_path),
            "Regular image path '{regular_path}' must not be classified as a raw block target"
        );
    }

    for raw_target in [
        "/dev/sdb",
        "/dev/disk2",
        "/dev/rdisk2",
        r"\\.\PhysicalDrive1",
        "//./PhysicalDrive1",
        r"\\?\Volume{1234}",
        r"\Device\Harddisk1\DR1",
        r"\??\PhysicalDrive1",
    ] {
        assert!(
            is_raw_block_device_target(raw_target),
            "Raw block device path '{raw_target}' must be classified as a raw block target"
        );
    }
}
