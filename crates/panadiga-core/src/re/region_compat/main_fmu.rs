//! Universal SSOT `MAIN` `<deviceinfo>` model/OEM guard patcher (`3410PQ`, `3060NP`, `3050UP`, `3360NA`, `3020PZ`, `ES35V_MAIN`, ...).

use anyhow::{Context, Result, bail};

use crate::constants::{EXPECTED_MAIN_3050UP_SIZE_BYTES, EXPECTED_MAIN_3060NP_SIZE_BYTES};
use crate::nvram::calculate_hashes;
use crate::ssot::registry::{BinaryPatchSiteSpec, HardwareProfileRegistry, MainBuildSpec};

use super::super::main_passthrough::EXPECTED_MAIN_3410PQ_SIZE;
use super::super::patch_spec::{
    PatchApplyAction, PatchSpec, apply_patch_specs_in_place, classify_patch_site,
};
use super::super::ssot_patches::parse_site_pair;
use super::types::{MainRegionCompatReport, RegionCompatMode};

/// Exact unpacked byte size of `MAIN3060NP` (`PANA_DVD.FRM` slot 2 / `PANA__SD.FRM`).
pub const EXPECTED_MAIN_3060NP_SIZE: usize = EXPECTED_MAIN_3060NP_SIZE_BYTES;
/// Exact unpacked byte size of `MAIN3050UP` (`DMR-EH55` NA/LA `PANA_DVD.FRM` / `PANA__SD.FRM`).
pub const EXPECTED_MAIN_3050UP_SIZE: usize = EXPECTED_MAIN_3050UP_SIZE_BYTES;

/// `3410PQ` `src/fmupre/pre_update_firm.c` model/OEM comparison pair (`VA 0x57498738`, 21 B).
pub const OFF_FMU_DEVINFO_3410PQ: usize = 0x0049_8738;
/// `3060NP` `src/fmupre/pre_update_firm.c` model/OEM comparison pair (`VA 0x574A01AA`, 21 B).
pub const OFF_FMU_DEVINFO_3060NP: usize = 0x004A_01AA;
/// `3050UP` `src/fmupre/pre_update_firm.c` model/OEM comparison pair (`VA 0x574A59EF`, 21 B).
pub const OFF_FMU_DEVINFO_3050UP: usize = 0x004A_59EF;

pub const ORIG_FMU_DEVINFO_3410PQ: [u8; 21] = [
    0xA0, 0x00, 0xC8, 0x05, 0xCC, 0xE2, 0x00, 0xFB, 0xAA, 0x90, 0x64, 0xF8, 0xBB, 0x2B, 0xF1, 0xAD,
    0xC8, 0x05, 0xCC, 0xD4, 0x00,
];
pub const PATCH_FMU_DEVINFO_3410PQ: [u8; 21] = [
    0xA0, 0x00, 0xCA, 0x05, 0xCC, 0xE2, 0x00, 0xFB, 0xAA, 0x90, 0x64, 0xF8, 0xBB, 0x2B, 0xF1, 0xAD,
    0xCA, 0x05, 0xCC, 0xD4, 0x00,
];

pub const ORIG_FMU_DEVINFO_3060NP: [u8; 21] = [
    0xA0, 0x00, 0xC8, 0x05, 0xCC, 0x0D, 0x01, 0xF8, 0xBA, 0x48, 0xFB, 0xAA, 0x90, 0x23, 0xF1, 0x96,
    0xC8, 0x05, 0xCC, 0xFF, 0x00,
];
pub const PATCH_FMU_DEVINFO_3060NP: [u8; 21] = [
    0xA0, 0x00, 0xCA, 0x05, 0xCC, 0x0D, 0x01, 0xF8, 0xBA, 0x48, 0xFB, 0xAA, 0x90, 0x23, 0xF1, 0x96,
    0xCA, 0x05, 0xCC, 0xFF, 0x00,
];

pub const ORIG_FMU_DEVINFO_3050UP: [u8; 21] = [
    0xA0, 0x00, 0xC8, 0x05, 0xCC, 0xE2, 0x00, 0xFB, 0xAA, 0x90, 0x4C, 0xF8, 0xBB, 0x27, 0xF1, 0xAD,
    0xC8, 0x05, 0xCC, 0xD4, 0x00,
];
pub const PATCH_FMU_DEVINFO_3050UP: [u8; 21] = [
    0xA0, 0x00, 0xCA, 0x05, 0xCC, 0xE2, 0x00, 0xFB, 0xAA, 0x90, 0x4C, 0xF8, 0xBB, 0x27, 0xF1, 0xAD,
    0xCA, 0x05, 0xCC, 0xD4, 0x00,
];

fn resolve_ssot_fmu_site(
    bin: &[u8],
) -> Result<(&'static MainBuildSpec, &'static BinaryPatchSiteSpec)> {
    let candidates: Vec<(&'static MainBuildSpec, &'static BinaryPatchSiteSpec)> =
        HardwareProfileRegistry::builtin()
            .bundle()
            .firmware_trains
            .values()
            .flat_map(|train| train.main_builds.iter())
            .filter_map(|build| {
                build
                    .fmu_devinfo_site
                    .as_ref()
                    .filter(|_| build.unpacked_size as usize == bin.len())
                    .map(|site| (build, site))
            })
            .collect();

    if candidates.is_empty() {
        bail!(
            "Unsupported MAIN size {} B: no SSOT MainBuildSpec with fmu_devinfo_site matches (expected e.g. 3410PQ={}, 3060NP={}, 3050UP={})",
            bin.len(),
            EXPECTED_MAIN_3410PQ_SIZE,
            EXPECTED_MAIN_3060NP_SIZE,
            EXPECTED_MAIN_3050UP_SIZE,
        );
    }

    // Prefer exact byte-window match if multiple trains ever share a binary size.
    for &(build, site) in &candidates {
        if let Some(off) = site.va.checked_sub(build.base_va).map(|v| v as usize)
            && let Ok((expect, replace)) = parse_site_pair(site)
            && let Some(slice) = bin.get(off..off + expect.len())
            && (slice == expect.as_slice() || slice == replace.as_slice())
        {
            return Ok((build, site));
        }
    }

    candidates
        .first()
        .copied()
        .context("SSOT FMU candidate list unexpectedly empty")
}

fn build_fmu_patch_spec<'a>(
    build: &'a MainBuildSpec,
    site: &'a BinaryPatchSiteSpec,
    expect: &'a [u8],
    replace: &'a [u8],
) -> PatchSpec<'a> {
    PatchSpec {
        name: &site.name,
        description: &site.description,
        va: site.va,
        base_va: build.base_va,
        expect,
        replace,
        required_len: Some(build.unpacked_size as usize),
        input_sha256: None,
    }
}

/// Inspects the `MAIN` `<deviceinfo>` model/OEM comparison site deterministically via SSOT.
pub fn inspect_main_region_compat(bin: &[u8]) -> Result<MainRegionCompatReport> {
    let (build, site) = resolve_ssot_fmu_site(bin)?;
    let (expect, replace) = parse_site_pair(site)?;
    let spec = build_fmu_patch_spec(build, site, &expect, &replace);
    let cls = classify_patch_site(bin, &spec, "BYPASS_MODEL_AND_OEM")?;
    let (_, sha256) = calculate_hashes(bin);
    Ok(MainRegionCompatReport {
        build_profile: build.build_id.clone(),
        size_bytes: bin.len(),
        va_hex: format!("0x{:08X}", cls.va),
        file_offset_hex: format!("0x{:08X}", cls.file_offset),
        state: cls.state.to_string(),
        actual_hex: hex::encode(cls.actual_bytes),
        sha256,
    })
}

/// Applies or restores `RegionCompatMode` atomically on an unpacked `MAIN` image in memory via SSOT.
pub fn patch_main_region_compat_in_place(
    bin: &mut [u8],
    mode: RegionCompatMode,
) -> Result<MainRegionCompatReport> {
    let (build, site) = resolve_ssot_fmu_site(bin)?;
    let (expect, replace) = parse_site_pair(site)?;
    let spec = build_fmu_patch_spec(build, site, &expect, &replace);
    let action = match mode {
        RegionCompatMode::BypassModelAndOem => PatchApplyAction::ApplyReplace,
        RegionCompatMode::FactoryStrict => PatchApplyAction::RestoreExpect,
    };
    apply_patch_specs_in_place(bin, &[(&spec, action)])?;
    inspect_main_region_compat(bin)
}
