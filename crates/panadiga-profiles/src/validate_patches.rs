#![deny(unsafe_code)]

//! Declarative patch-site, SATA-bridge reset, HDD autoboot ABI, and `MAIN` build validation
//! for firmware train manifests (`validate_patches.rs`).

use std::collections::HashSet;

use crate::hex_serde::parse_hex_bytes;
use crate::span::AddrSpan;
use crate::types::{
    BinaryPatchSiteSpec, FirmwareTrainProfile, HddAutobootSpec, MainBuildSpec, ProgBgoUnbrickSpec,
    SataBridgeResetSpec,
};
use crate::validate::{CheckTracker, MIN_CRITICAL_IPL_GUARD_BYTES, check_hex_digest};
use crate::validate_bgo::parse_bgo_geometry_tag;

fn validate_patch_site(
    owner: &str,
    base_va: u32,
    expected_size: u32,
    site: &BinaryPatchSiteSpec,
    tr: &mut CheckTracker,
) {
    tr.check(!site.name.trim().is_empty(), || {
        format!("{owner}: patch site name cannot be empty")
    });
    let expect_bytes = parse_hex_bytes(&site.expect_hex);
    let replace_bytes = parse_hex_bytes(&site.replace_hex);
    let image_span = AddrSpan::from_base_len_u32(base_va, expected_size);
    tr.check(image_span.contains_addr(u64::from(site.va)), || {
        format!(
            "{owner}: site '{}' VA 0x{:08X} out of bounds for base 0x{base_va:08X} / size {expected_size}",
            site.name, site.va
        )
    });
    tr.check(expect_bytes.is_ok() && replace_bytes.is_ok(), || {
        format!("{owner}: site '{}' contains invalid hex bytes", site.name)
    });
    if let (Ok(exp), Ok(rep)) = (expect_bytes, replace_bytes) {
        tr.check(exp.len() == rep.len(), || {
            format!(
                "{owner}: site '{}' expect length ({}) != replace length ({})",
                site.name,
                exp.len(),
                rep.len()
            )
        });
        let site_span = AddrSpan::from_base_len_u32(site.va, exp.len() as u32);
        tr.check(image_span.contains_span(site_span), || {
            format!(
                "{owner}: site '{}' VA 0x{:08X} (+{} B) out of bounds for base 0x{base_va:08X} / size {expected_size}",
                site.name, site.va, exp.len()
            )
        });
    }
}

fn validate_sata_reset_spec(owner: &str, spec: &SataBridgeResetSpec, tr: &mut CheckTracker) {
    tr.check(spec.expected_size > 0, || {
        format!("{owner}: sata_bridge_reset_spec.expected_size must be > 0")
    });
    tr.check(spec.patched_wait_ms > spec.factory_wait_ms, || {
        format!(
            "{owner}: patched_wait_ms ({}) must exceed factory_wait_ms ({})",
            spec.patched_wait_ms, spec.factory_wait_ms
        )
    });
    tr.check(spec.sleep_callee_va != 0, || {
        format!("{owner}: sleep_callee_va must be non-zero")
    });
    tr.check(check_hex_digest(spec.orig_sha256.as_deref()), || {
        format!("{owner}: invalid orig_sha256")
    });
    tr.check(check_hex_digest(spec.patched_sha256.as_deref()), || {
        format!("{owner}: invalid patched_sha256")
    });
    validate_patch_site(owner, spec.base_va, spec.expected_size, &spec.site, tr);
}

fn validate_nor_loader_sata_reset_spec(
    owner: &str,
    spec: &crate::types::NorLoaderSataBridgeResetSpec,
    tr: &mut CheckTracker,
) {
    tr.check(spec.expected_nor_size > 0, || {
        format!("{owner}: expected_nor_size must be > 0")
    });
    tr.check(spec.patched_wait_ms > spec.factory_wait_ms, || {
        format!(
            "{owner}: patched_wait_ms ({}) must exceed factory_wait_ms ({})",
            spec.patched_wait_ms, spec.factory_wait_ms
        )
    });
    tr.check(
        check_hex_digest(spec.nor_dump_repaired_sha256.as_deref()),
        || format!("{owner}: invalid nor_dump_repaired_sha256"),
    );
    tr.check(
        check_hex_digest(spec.nor_sata300ms_sha256.as_deref()),
        || format!("{owner}: invalid nor_sata300ms_sha256"),
    );
    validate_patch_site(owner, spec.base_va, spec.expected_nor_size, &spec.site, tr);
}

fn validate_hdd_autoboot_spec(train_id: &str, spec: &HddAutobootSpec, tr: &mut CheckTracker) {
    let owner = format!("train '{train_id}' hdd_autoboot_spec");
    let hook_bytes = parse_hex_bytes(&spec.hook_expect_hex);
    tr.check(hook_bytes.as_ref().is_ok_and(|b| b.len() == 7), || {
        format!("{owner}: hook_expect_hex must decode to exactly 7 bytes")
    });
    tr.check(
        spec.hook_offset.saturating_add(7) <= spec.expected_size
            && spec.payload_offset < spec.expected_size,
        || {
            format!(
                "{owner}: hook_offset (0x{:X}) or payload_offset (0x{:X}) exceeds expected_size {}",
                spec.hook_offset, spec.payload_offset, spec.expected_size
            )
        },
    );
    tr.check(spec.main_va_min < spec.main_va_max, || {
        format!(
            "{owner}: main_va_min (0x{:08X}) must be < main_va_max (0x{:08X})",
            spec.main_va_min, spec.main_va_max
        )
    });
    let norfrom_off = spec.norfrom_fvu_base_va & 0x00FF_FFFF;
    tr.check(norfrom_off >= MIN_CRITICAL_IPL_GUARD_BYTES, || {
        format!(
            "{owner}: norfrom_fvu_base_va 0x{:08X} overlaps immutable IPL guard < 0x{:X}",
            spec.norfrom_fvu_base_va, MIN_CRITICAL_IPL_GUARD_BYTES
        )
    });
    if let Some(bypass) = &spec.norfrom_sd_trap_bypass {
        let exp = parse_hex_bytes(&bypass.expect_hex);
        let rep = parse_hex_bytes(&bypass.replace_hex);
        tr.check(
            exp.as_ref()
                .is_ok_and(|e| rep.as_ref().is_ok_and(|r| e.len() == r.len())),
            || format!("{owner}: norfrom_sd_trap_bypass expect_hex/replace_hex invalid or unequal length"),
        );
        tr.check(
            bypass
                .va
                .checked_sub(spec.base_va)
                .is_some_and(|off| off < spec.expected_size),
            || {
                format!(
                    "{owner}: norfrom_sd_trap_bypass VA 0x{:08X} out of bounds",
                    bypass.va
                )
            },
        );
    }
    let s = &spec.symbols;
    let symbol_vas = [
        s.dcache_purge_va,
        s.uart0_getc_nb_va,
        s.uart0_printf_va,
        s.check_update_flag_va,
        s.hdd_max_lba_va,
        s.hdd_read_va,
        s.sd_init_va,
        s.stop_timer_irq_va,
        s.feistel_decrypt_va,
        s.extrhead_get_size_va,
        s.extrhead_check_hdr_va,
        s.extrhead_is_comp_va,
        s.extrhead_get_src_va,
        s.extrhead_get_entry_va,
        s.extrhead_uncomp_va,
        s.fat_mount_va,
        s.fat_open_va,
        s.fat_close_va,
        s.disable_irq_va,
        s.memcpy_va,
        s.sleep_10ms_va,
    ];
    tr.check(symbol_vas.iter().all(|&va| va != 0), || {
        format!("{owner}: all 21 hdd_autoboot_spec.symbols VAs must be non-zero")
    });
}

fn validate_main_build_spec(train_id: &str, build: &MainBuildSpec, tr: &mut CheckTracker) {
    let owner = format!("train '{train_id}' main_build '{}'", build.build_id);
    tr.check(!build.build_id.trim().is_empty(), || {
        format!("train '{train_id}': main_build.build_id cannot be empty")
    });
    tr.check(
        (1..=10).contains(&build.slot_name.len()) && build.slot_name.is_ascii(),
        || {
            format!(
                "{owner}: slot_name '{}' must be 1..=10 ASCII chars",
                build.slot_name
            )
        },
    );
    tr.check(build.unpacked_size > 0, || {
        format!("{owner}: unpacked_size must be > 0")
    });
    tr.check(check_hex_digest(build.unpacked_sha256.as_deref()), || {
        format!("{owner}: invalid unpacked_sha256")
    });
    tr.check(
        check_hex_digest(build.patched_unpacked_sha256.as_deref()),
        || format!("{owner}: invalid patched_unpacked_sha256"),
    );
    if let Some(detect_va) = build.native_bgo_detect_va {
        let in_bounds = detect_va
            .checked_sub(build.base_va)
            .and_then(|off| off.checked_add(4))
            .is_some_and(|end| end <= build.unpacked_size);
        tr.check(in_bounds, || {
            format!("{owner}: native_bgo_detect_va 0x{detect_va:08X} out of MAIN image bounds")
        });
    }
    if let Some(flash_base) = build.native_bgo_flash_base_va
        && let (_, Some(tag_va)) = parse_bgo_geometry_tag(&build.native_bgo_geometry_id)
    {
        tr.check(flash_base == tag_va, || {
            format!(
                "{owner}: native_bgo_flash_base_va 0x{flash_base:08X} != tag '{}' base 0x{tag_va:08X}",
                build.native_bgo_geometry_id
            )
        });
    }
    if let Some(reset_spec) = &build.sata_bridge_reset_spec {
        tr.check(
            reset_spec.base_va == build.base_va && reset_spec.expected_size == build.unpacked_size,
            || {
                format!(
                    "{owner}: sata_bridge_reset_spec (base=0x{:08X}, size={}) must match MAIN (base=0x{:08X}, size={})",
                    reset_spec.base_va,
                    reset_spec.expected_size,
                    build.base_va,
                    build.unpacked_size
                )
            },
        );
        validate_sata_reset_spec(&owner, reset_spec, tr);
    }
    if let Some(devinfo_site) = &build.fmu_devinfo_site {
        validate_patch_site(&owner, build.base_va, build.unpacked_size, devinfo_site, tr);
    }
    for site in &build.av_passthrough_sites {
        validate_patch_site(&owner, build.base_va, build.unpacked_size, site, tr);
    }
    for site in &build.region_localization_sites {
        validate_patch_site(&owner, build.base_va, build.unpacked_size, site, tr);
    }
    if let Some(a) = &build.bgo_retarget_anchors {
        let (f_cap, f_va) = parse_bgo_geometry_tag(&a.factory_geometry_id);
        let (t_cap, t_va) = parse_bgo_geometry_tag(&a.target_geometry_id);
        tr.check(f_cap.is_some() && f_va.is_some(), || {
            format!(
                "{owner}: invalid bgo_retarget_anchors.factory_geometry_id '{}'",
                a.factory_geometry_id
            )
        });
        tr.check(t_cap.is_some() && t_va.is_some(), || {
            format!(
                "{owner}: invalid bgo_retarget_anchors.target_geometry_id '{}'",
                a.target_geometry_id
            )
        });
        for (field, va) in [
            ("nfd_text_base_va", a.nfd_text_base_va),
            ("rodata_table_base_va", a.rodata_table_base_va),
            ("bss_cached_end_site_va", a.bss_cached_end_site_va),
            ("crt0_uncached_end_site_va", a.crt0_uncached_end_site_va),
            ("sbrk_uncached_end_site_va", a.sbrk_uncached_end_site_va),
            ("cave_va", a.cave_va),
        ] {
            let in_bounds = va
                .checked_sub(build.base_va)
                .and_then(|off| off.checked_add(4))
                .is_some_and(|end| end <= build.unpacked_size);
            tr.check(in_bounds, || {
                format!("{owner}: bgo_retarget_anchors.{field} 0x{va:08X} out of MAIN bounds")
            });
        }
        tr.check(
            a.bss_reserved_base_va > a.bss_cached_end_orig
                && (a.bss_reserved_base_va & 0x0FFF) == 0,
            || {
                format!(
                    "{owner}: bgo_retarget_anchors.bss_reserved_base_va 0x{:08X} must be 4 KiB aligned and > bss_cached_end_orig 0x{:08X}",
                    a.bss_reserved_base_va, a.bss_cached_end_orig
                )
            },
        );
    }
}

fn validate_prog_bgo_unbrick_spec(owner: &str, spec: &ProgBgoUnbrickSpec, tr: &mut CheckTracker) {
    tr.check(spec.expected_size > 0, || {
        format!("{owner}: prog_bgo_unbrick_spec.expected_size must be > 0")
    });
    let span = AddrSpan::from_base_len_u32(spec.base_va, spec.expected_size);
    tr.check(span.contains_addr(u64::from(spec.nfrom_format_va)), || {
        format!(
            "{owner}: nfrom_format_va 0x{:08X} out of PROG bounds",
            spec.nfrom_format_va
        )
    });
    tr.check(
        span.contains_addr(u64::from(spec.panamon1_entry_va)),
        || {
            format!(
                "{owner}: panamon1_entry_va 0x{:08X} out of PROG bounds",
                spec.panamon1_entry_va
            )
        },
    );
    for site in [
        &spec.bgo_sum_site,
        &spec.devinfo_site,
        &spec.bgo_init_call_site,
        &spec.bgo_fail_hook_autoformat_site,
        &spec.bgo_fail_hook_monitor_site,
    ] {
        validate_patch_site(owner, spec.base_va, spec.expected_size, site, tr);
    }
}

pub(super) fn validate_train_patch_specs(trn: &FirmwareTrainProfile, tr: &mut CheckTracker) {
    if let Some(unbrick_spec) = &trn.prog_bgo_unbrick_spec {
        let owner = format!("train '{}' prog_bgo_unbrick_spec", trn.id);
        validate_prog_bgo_unbrick_spec(&owner, unbrick_spec, tr);
    }
    if let Some(reset_spec) = &trn.prog_sata_bridge_reset_spec {
        let owner = format!("train '{}' prog_sata_bridge_reset_spec", trn.id);
        validate_sata_reset_spec(&owner, reset_spec, tr);
    }
    if let Some(nor_spec) = &trn.nor_loader_sata_bridge_reset_spec {
        let owner = format!("train '{}' nor_loader_sata_bridge_reset_spec", trn.id);
        validate_nor_loader_sata_reset_spec(&owner, nor_spec, tr);
    }
    if let Some(autoboot) = &trn.hdd_autoboot_spec {
        validate_hdd_autoboot_spec(&trn.id, autoboot, tr);
    }
    if let Some(anchors) = &trn.nor_crypto_anchors {
        let owner = format!("train '{}' nor_crypto_anchors", trn.id);
        tr.check(
            check_hex_digest(Some(anchors.verified_full_roundtrip_sha256.as_str())),
            || format!("{owner}: invalid verified_full_roundtrip_sha256"),
        );
        tr.check(
            parse_hex_bytes(&anchors.keysched_iv_hex).is_ok_and(|b| b.len() == 4),
            || format!("{owner}: keysched_iv_hex must decode to 4 bytes"),
        );
        tr.check(!anchors.feistel_key_id.trim().is_empty(), || {
            format!("{owner}: feistel_key_id cannot be empty")
        });
    }
    if let Some(avdd) = &trn.avdd_mv3base_verified_mmio_map {
        let owner = format!("train '{}' avdd_mv3base_verified_mmio_map", trn.id);
        tr.check(avdd.entry_count > 0, || {
            format!("{owner}: entry_count must be > 0")
        });
        tr.check(avdd.dacout1 != avdd.intmask1, || {
            format!(
                "{owner}: DACOUT1 (0x{:08X}) must not equal INTMASK1 (0x{:08X})",
                avdd.dacout1, avdd.intmask1
            )
        });
    }
    let mut seen_ids = HashSet::new();
    let mut seen_sizes = HashSet::new();
    for build in &trn.main_builds {
        let fold = build.build_id.trim().to_ascii_uppercase();
        tr.check(seen_ids.insert(fold.clone()), || {
            format!(
                "train '{}': duplicate main_build id '{}'",
                trn.id, build.build_id
            )
        });
        tr.check(seen_sizes.insert(build.unpacked_size), || {
            format!(
                "train '{}': duplicate main_build unpacked_size {} B (ambiguous dispatch)",
                trn.id, build.unpacked_size
            )
        });
        validate_main_build_spec(&trn.id, build, tr);
    }
}
