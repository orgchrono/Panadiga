#![deny(unsafe_code)]

//! CLI arguments for deterministic FAT16B (`0x06`) SD recovery card creation (`panadiga sd`).

use std::path::PathBuf;

use clap::{Args, Subcommand};

#[derive(Args, Debug)]
pub struct SdArgs {
    #[command(subcommand)]
    pub action: SdActions,
}

#[derive(Subcommand, Debug)]
pub enum SdActions {
    /// Inspect host drives for safe SD card recovery targets and SDXC >= 64 GiB advisories
    #[command(name = "targets")]
    Targets {
        /// Exports structured JSON target drive list (`-` emits stdout JSON)
        #[arg(short, long, value_name = "JSON_FILE")]
        json: Option<PathBuf>,
    },

    /// Create a deterministic FAT16B (0x06, 32 MiB default) SD recovery image or flash an SD card
    #[command(name = "create")]
    Create(Box<SdCreateArgs>),
}

#[derive(Args, Debug)]
pub struct SdCreateArgs {
    /// Output standalone raw FAT16B `.img` file path (safe offline mode)
    #[arg(long, value_name = "IMG_FILE")]
    pub out: Option<PathBuf>,

    /// Target physical SD card device (`StorageMediaRole::SdCard` enforced; e.g. `\\.\PhysicalDrive2` or `/dev/sdb`)
    #[arg(long, value_name = "DEVICE")]
    pub device: Option<String>,

    /// FAT16B partition volume size in MiB (`32..=256`, default `32` MiB = 65536 sectors)
    #[arg(long, default_value_t = 32)]
    pub volume_mb: u32,

    /// Prebuilt optional `PANA__SD.FRM` file placed verbatim alongside `DIGADIAG.FRM`
    #[arg(long, value_name = "PANA_SD_FRM")]
    pub pana_sd: Option<PathBuf>,

    /// Include `PANA__SD.FRM` when auto-composing via `prepare_sd_unbrick_kit`
    #[arg(long)]
    pub include_pana_sd: bool,

    #[command(flatten)]
    pub common: super::RecoveryMediaCommonArgs,
}
