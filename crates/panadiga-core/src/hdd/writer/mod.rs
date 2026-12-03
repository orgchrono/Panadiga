//! Cross-Platform Physical HDD / SSD & SD Safe Block Discovery and Writer.

mod block_ops;
pub mod composed_flash;
mod discovery;
mod discovery_unix;
mod discovery_win;
pub mod eh55_flash;
/// Domain-neutral alias for the Panasonic DIGA physical HDD/flash writer subsystem.
pub use eh55_flash as diga_hdd_flash;
pub mod raw_device;
mod types;
pub mod win_ioctl;

pub use block_ops::{
    DriveWriteReport, is_forbidden_nvme_or_raw_nt_path, is_unconditional_os_boot_disk,
    open_verified_block_device, restore_meihdfs_from_mirrors,
    validate_strict_windows_physical_drive_path, verify_safety_lockout,
    verify_safety_lockout_with_os_disks, verify_target_identity_confirmation,
    write_meihdfs_procedural_to_drive, write_raw_image_to_drive,
};
pub use composed_flash::{
    ComposedHddFlashReport, ComposedHddFlashRequest, execute_composed_meihfs_hdd_flash,
};
pub use discovery::{
    list_drives_by_role, list_hard_disk_drives, list_physical_drives, list_sd_card_drives,
    resolve_mount_point_to_block_device, unmount_drive_partitions,
};
pub use eh55_flash::{
    EH55_BACKUP_SECTOR_COUNT, EH55_FLASH_CHUNK_BYTES, EH55_MIRROR_MAIN_BACKSTEP_LBAS,
    Eh55FlashProgress, Eh55FlashStage, Eh55HddFlashReport, Eh55HddFlashRequest, SafeTargetDiskInfo,
    compute_eh55_mirror_main_lba, compute_eh55_mirror_main_lba as compute_diga_mirror_main_lba,
    enrich_safe_target_disks, execute_eh55_hdd_flash,
    execute_eh55_hdd_flash as flash_diga_physical_hdd, inspect_safe_target_disks,
    preflight_and_open_writable_hdd,
};
/// Domain-neutral aliases for Panasonic DIGA physical flash writer types.
pub type DigaFlashStage = Eh55FlashStage;
pub type DigaFlashProgress = Eh55FlashProgress;
pub type DigaHddFlashRequest = Eh55HddFlashRequest;
pub type DigaHddFlashReport = Eh55HddFlashReport;
pub use raw_device::{
    BUS_TYPE_NVME, BlockFlashDevice, FileBackedMockFlashDevice, PhysicalFlashDevice,
    UnixPhysicalFlashDevice, WindowsPhysicalFlashDevice, open_physical_flash_device,
    readback_sha256_verify, write_chunked_bytes,
};
pub use types::{
    MountedPartitionInfo, PhysicalDriveInfo, StorageMediaRole, classify_drive_role,
    filter_drives_by_role,
};

#[cfg(test)]
mod tests;
