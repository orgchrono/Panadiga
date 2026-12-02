#![deny(unsafe_code)]

//! Opt-in, fail-closed post-`RESET-` timing patch (`2 ms` -> `1000 ms`) for SATA-to-PATA bridges
//! (e.g. StarTech `IDE2SAT2` / Marvell `88SA8052` + `SAMSUNG HM251JI`) on Panasonic DIGA `Loader ver0.61`.
//!
//! Hardware trace and SDRAM validation proved that after the factory `25 us` `RESET-` pulse,
//! stock `PROG061` (`0x5041D928`) and `MAIN3060NP` (`0x571122B2`) call `udelay(2000)` before
//! polling `BSY`, exiting before `IDE2SAT2` asserts `BSY` (~32 ms) / `DRDY` (~555 ms). Replacing the
//! 11-byte call site with `MOV 100, D0; MOV D2, D1; CALL rtsd_sleep_10ms` yields an exact `1000 ms`
//! wait (`100 x 10 ms` RTOS ticks) in both `PROG061` (`0x50431303`) and `MAIN3060NP` (`0x574E6BBD`).

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use super::patch_spec::{PatchSpec, classify_patch_site};
use super::ssot_patches::{
    apply_ssot_sata_reset_fix_in_place, find_main_build_by_id, find_main_build_by_size,
    find_prog_sata_reset_spec, inspect_ssot_sata_reset_site,
};

/// File offset inside raw `PROG061` (`262,144 B`, `VA 0x5041D928`) of the `2000 us` post-reset wait.
pub const OFF_PROG061_SATA_BRIDGE_RESET_WAIT: usize = 0x0001_D928;
/// Exact 11-byte factory sequence at `PROG061` `0x5041D928` (`MOV 0x07D0,D0; MOV D2,D1; CALL 0x5041B3E6`).
pub const ORIG_PROG061_SATA_BRIDGE_RESET_WAIT: [u8; 11] = [
    0x2C, 0xD0, 0x07, 0x89, 0xDD, 0xBA, 0xDA, 0xFF, 0xFF, 0x00, 0x00,
];
/// Patched 11-byte sequence at `PROG061` `0x5041D928` (`MOV 30,D0; MOV D2,D1; CALL 0x50431303` = `300 ms`).
pub const PATCH_PROG061_SATA_BRIDGE_RESET_WAIT: [u8; 11] = [
    0x2C, 0x1E, 0x00, 0x89, 0xDD, 0xD7, 0x39, 0x01, 0x00, 0x00, 0x00,
];

/// File offset inside unpacked `MAIN3060NP` (`13,427,852 B`, `VA 0x571122B2`) of the `2000 us` post-reset wait.
pub const OFF_MAIN3060NP_SATA_BRIDGE_RESET_WAIT: usize = 0x0011_22B2;
/// Exact 11-byte factory sequence at `MAIN3060NP` `0x571122B2` (`MOV 0x07D0,D0; MOV D2,D1; CALL 0x5710EC5D`).
pub const ORIG_MAIN3060NP_SATA_BRIDGE_RESET_WAIT: [u8; 11] = [
    0x2C, 0xD0, 0x07, 0x89, 0xDD, 0xA7, 0xC9, 0xFF, 0xFF, 0x00, 0x00,
];
/// Patched 11-byte sequence at `MAIN3060NP` `0x571122B2` (`MOV 100,D0; MOV D2,D1; CALL 0x574E6BBD` = `1000 ms`).
pub const PATCH_MAIN3060NP_SATA_BRIDGE_RESET_WAIT: [u8; 11] = [
    0x2C, 0x64, 0x00, 0x89, 0xDD, 0x07, 0x49, 0x3D, 0x00, 0x00, 0x00,
];

/// File offset inside unpacked `MAIN3410PQ` (`13,003,052 B`, Brazilian `PAL-M`, `VA 0x5710A9D0`) of the `2000 us` post-reset wait.
pub const OFF_MAIN3410PQ_SATA_BRIDGE_RESET_WAIT: usize = 0x0010_A9D0;
/// Exact 11-byte factory sequence at `MAIN3410PQ` `0x5710A9D0` (`MOV 0x07D0,D0; MOV D2,D1; CALL 0x5710737B`).
pub const ORIG_MAIN3410PQ_SATA_BRIDGE_RESET_WAIT: [u8; 11] = ORIG_MAIN3060NP_SATA_BRIDGE_RESET_WAIT;
/// Patched 11-byte sequence at `MAIN3410PQ` `0x5710A9D0` (`MOV 100,D0; MOV D2,D1; CALL 0x574DF538` = `1000 ms`).
pub const PATCH_MAIN3410PQ_SATA_BRIDGE_RESET_WAIT: [u8; 11] = [
    0x2C, 0x64, 0x00, 0x89, 0xDD, 0x64, 0x4B, 0x3D, 0x00, 0x00, 0x00,
];

/// Canonical inspected site states for [`SataBridgeResetSiteStatus::state`].
pub const SATA_BRIDGE_STATE_FACTORY_2MS: &str = "FACTORY_2MS";
pub const SATA_BRIDGE_STATE_WAIT_1000MS: &str = "SATA_BRIDGE_1000MS";
pub const SATA_BRIDGE_STATE_MISMATCH: &str = "UNKNOWN_OR_MISMATCH";

/// Mode selecting factory `2 ms` wait vs SATA-bridge `1000 ms` post-reset wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SataBridgeResetFixMode {
    #[default]
    FactoryOriginal,
    Wait1000Ms,
}

/// Deterministic inspection result for a single SATA-bridge hard-reset timing site.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SataBridgeResetSiteStatus {
    pub target: String,
    pub va_hex: String,
    pub file_offset_hex: String,
    pub state: String,
    pub bytes_hex: String,
}

pub(crate) fn inspect_site(
    target: &str,
    buf: &[u8],
    spec: &PatchSpec<'_>,
) -> Result<SataBridgeResetSiteStatus> {
    let cls = classify_patch_site(buf, spec, SATA_BRIDGE_STATE_WAIT_1000MS)?;
    let state = if cls.state == "FACTORY" {
        SATA_BRIDGE_STATE_FACTORY_2MS
    } else {
        cls.state
    };
    Ok(SataBridgeResetSiteStatus {
        target: target.to_string(),
        va_hex: format!("0x{:08X}", cls.va),
        file_offset_hex: format!("0x{:06X}", cls.file_offset),
        state: state.to_string(),
        bytes_hex: hex::encode(cls.actual_bytes),
    })
}

fn find_main_reset_spec(
    build_id: &str,
) -> Result<&'static crate::ssot::registry::SataBridgeResetSpec> {
    let (_, build) = find_main_build_by_id(build_id)
        .with_context(|| format!("No SSOT main_build entry for '{build_id}'"))?;
    build.sata_bridge_reset_spec.as_ref().with_context(|| {
        format!("MAIN{build_id} SSOT entry does not define sata_bridge_reset_spec")
    })
}

/// Inspects `PROG061` `0x5041D928` for factory `2 ms` vs `SATA_BRIDGE_1000MS` (`fail-closed` bounds).
pub fn inspect_prog061_sata_bridge_reset_site(buf: &[u8]) -> Result<SataBridgeResetSiteStatus> {
    inspect_prog_sata_bridge_reset_site_for_profile(buf, "ver061")
}

/// Inspects an unpacked `PROG` binary against the SSOT SATA-bridge reset spec for `loader_profile_key`.
pub fn inspect_prog_sata_bridge_reset_site_for_profile(
    buf: &[u8],
    loader_profile_key: &str,
) -> Result<SataBridgeResetSiteStatus> {
    let (_, spec) = find_prog_sata_reset_spec(loader_profile_key).with_context(|| {
        format!(
            "No SSOT prog_sata_bridge_reset_spec for loader profile '{}'",
            loader_profile_key
        )
    })?;
    inspect_ssot_sata_reset_site(buf, spec)
}

/// Inspects unpacked `MAIN3060NP` `0x571122B2` for factory `2 ms` vs `SATA_BRIDGE_1000MS`.
pub fn inspect_main3060np_sata_bridge_reset_site(buf: &[u8]) -> Result<SataBridgeResetSiteStatus> {
    inspect_ssot_sata_reset_site(buf, find_main_reset_spec("3060NP")?)
}

/// Inspects unpacked `MAIN3410PQ` `0x5710A9D0` (Brazilian `PAL-M`) for factory `2 ms` vs `SATA_BRIDGE_1000MS`.
pub fn inspect_main3410pq_sata_bridge_reset_site(buf: &[u8]) -> Result<SataBridgeResetSiteStatus> {
    inspect_ssot_sata_reset_site(buf, find_main_reset_spec("3410PQ")?)
}

/// Inspects any SSOT-registered `MAIN` binary (`3060NP`, `3410PQ`, etc.) for factory `2 ms` vs `SATA_BRIDGE_1000MS`.
pub fn inspect_main_sata_bridge_reset_site(buf: &[u8]) -> Result<SataBridgeResetSiteStatus> {
    let Some((_, build)) = find_main_build_by_size(buf.len()) else {
        bail!(
            "Unsupported MAIN size {} B for SSOT SATA-bridge reset inspection",
            buf.len()
        );
    };
    let spec = build.sata_bridge_reset_spec.as_ref().with_context(|| {
        format!(
            "MAIN{} SSOT entry does not define sata_bridge_reset_spec",
            build.build_id
        )
    })?;
    inspect_ssot_sata_reset_site(buf, spec)
}

/// Applies or restores the `1000 ms` SATA-bridge reset wait in `PROG061` (`fail-closed`).
pub fn apply_prog061_sata_bridge_reset_fix_in_place(
    buf: &mut [u8],
    mode: SataBridgeResetFixMode,
) -> Result<()> {
    apply_prog_sata_bridge_reset_fix_for_profile_in_place(buf, "ver061", mode)
}

/// Applies or restores the SSOT SATA-bridge reset wait on a `PROG` binary for `loader_profile_key`.
pub fn apply_prog_sata_bridge_reset_fix_for_profile_in_place(
    buf: &mut [u8],
    loader_profile_key: &str,
    mode: SataBridgeResetFixMode,
) -> Result<()> {
    let (_, spec) = find_prog_sata_reset_spec(loader_profile_key).with_context(|| {
        format!(
            "No SSOT prog_sata_bridge_reset_spec for loader profile '{}'",
            loader_profile_key
        )
    })?;
    apply_ssot_sata_reset_fix_in_place(buf, spec, mode)
}

/// Applies or restores the `1000 ms` SATA-bridge reset wait in `MAIN3060NP` (`fail-closed`).
pub fn apply_main3060np_sata_bridge_reset_fix_in_place(
    buf: &mut [u8],
    mode: SataBridgeResetFixMode,
) -> Result<()> {
    apply_ssot_sata_reset_fix_in_place(buf, find_main_reset_spec("3060NP")?, mode)
}

/// Applies or restores the `1000 ms` SATA-bridge reset wait in `MAIN3410PQ` (`fail-closed`).
pub fn apply_main3410pq_sata_bridge_reset_fix_in_place(
    buf: &mut [u8],
    mode: SataBridgeResetFixMode,
) -> Result<()> {
    apply_ssot_sata_reset_fix_in_place(buf, find_main_reset_spec("3410PQ")?, mode)
}

/// Applies or restores the `1000 ms` SATA-bridge reset wait on any SSOT-registered `MAIN` build.
pub fn apply_main_sata_bridge_reset_fix_in_place(
    buf: &mut [u8],
    mode: SataBridgeResetFixMode,
) -> Result<()> {
    let Some((_, build)) = find_main_build_by_size(buf.len()) else {
        bail!(
            "Unsupported MAIN size {} B for SSOT SATA-bridge reset fix",
            buf.len()
        );
    };
    let spec = build.sata_bridge_reset_spec.as_ref().with_context(|| {
        format!(
            "MAIN{} SSOT entry does not define sata_bridge_reset_spec",
            build.build_id
        )
    })?;
    apply_ssot_sata_reset_fix_in_place(buf, spec, mode)
}

#[cfg(test)]
#[path = "sata_bridge_fix_tests.rs"]
mod tests;
