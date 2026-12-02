use std::path::PathBuf;

use crate::nvram::calculate_hashes;
use crate::re::bgo_unbrick::PROG061_EXPECTED_SIZE;
use crate::re::main_passthrough::{EXPECTED_MAIN_3410PQ_SIZE, MAIN_BASE_VA};
use crate::re::mn10300_emu::Mn103Vm;
use crate::re::region_compat::EXPECTED_MAIN_3060NP_SIZE;

use super::*;

type InspectFn = fn(&[u8]) -> Result<SataBridgeResetSiteStatus>;
type ApplyFn = fn(&mut [u8], SataBridgeResetFixMode) -> Result<()>;

fn verify_call32_encoding(
    patch: &[u8; 11],
    call_va: u32,
    expected_target_va: u32,
    expected_ticks: u16,
) {
    assert_eq!(patch[0], 0x2C);
    assert_eq!(u16::from_le_bytes([patch[1], patch[2]]), expected_ticks);
    assert_eq!(patch[3], 0x89);
    assert_eq!(patch[4], 0xDD);
    let disp = i32::from_le_bytes([patch[5], patch[6], patch[7], patch[8]]);
    let target = call_va.wrapping_add_signed(disp);
    assert_eq!(target, expected_target_va);
    assert_eq!(&patch[9..11], &[0x00, 0x00]);
}

fn assert_synthetic_roundtrip_and_fail_closed(
    size: usize,
    offset: usize,
    orig: &[u8; 11],
    patch: &[u8; 11],
    inspect_fn: InspectFn,
    apply_fn: ApplyFn,
) {
    let mut buf = vec![0xA5u8; size];
    assert!(apply_fn(&mut buf, SataBridgeResetFixMode::Wait1000Ms).is_err());
    assert_eq!(&buf[offset..offset + 11], &[0xA5u8; 11]);

    buf[offset..offset + 11].copy_from_slice(orig);
    assert_eq!(
        inspect_fn(&buf).unwrap().state,
        SATA_BRIDGE_STATE_FACTORY_2MS
    );

    apply_fn(&mut buf, SataBridgeResetFixMode::Wait1000Ms).unwrap();
    assert_eq!(&buf[offset..offset + 11], patch);
    assert_eq!(
        inspect_fn(&buf).unwrap().state,
        SATA_BRIDGE_STATE_WAIT_1000MS
    );

    // Idempotent reapply must succeed; corrupting a single byte must fail closed without mutation.
    apply_fn(&mut buf, SataBridgeResetFixMode::Wait1000Ms).unwrap();
    buf[offset + 5] ^= 0xFF;
    let corrupted = buf[offset..offset + 11].to_vec();
    assert!(apply_fn(&mut buf, SataBridgeResetFixMode::FactoryOriginal).is_err());
    assert_eq!(&buf[offset..offset + 11], corrupted.as_slice());

    buf[offset + 5] ^= 0xFF;
    apply_fn(&mut buf, SataBridgeResetFixMode::FactoryOriginal).unwrap();
    assert_eq!(
        inspect_fn(&buf).unwrap().state,
        SATA_BRIDGE_STATE_FACTORY_2MS
    );
}

#[test]
fn verifies_mn103s_encoding_and_fail_closed_roundtrips() {
    for (patch, call_va, target_va, expected_ticks) in [
        (
            &PATCH_PROG061_SATA_BRIDGE_RESET_WAIT,
            0x5041_D92C,
            0x5043_1303,
            30,
        ),
        (
            &PATCH_MAIN3060NP_SATA_BRIDGE_RESET_WAIT,
            0x5711_22B6,
            0x574E_6BBD,
            100,
        ),
        (
            &PATCH_MAIN3410PQ_SATA_BRIDGE_RESET_WAIT,
            0x5710_A9D4,
            0x574D_F538,
            100,
        ),
    ] {
        verify_call32_encoding(patch, call_va, target_va, expected_ticks);
    }

    for (size, offset, orig, patch, inspect_fn, apply_fn) in [
        (
            PROG061_EXPECTED_SIZE,
            OFF_PROG061_SATA_BRIDGE_RESET_WAIT,
            &ORIG_PROG061_SATA_BRIDGE_RESET_WAIT,
            &PATCH_PROG061_SATA_BRIDGE_RESET_WAIT,
            inspect_prog061_sata_bridge_reset_site as InspectFn,
            apply_prog061_sata_bridge_reset_fix_in_place as ApplyFn,
        ),
        (
            EXPECTED_MAIN_3060NP_SIZE,
            OFF_MAIN3060NP_SATA_BRIDGE_RESET_WAIT,
            &ORIG_MAIN3060NP_SATA_BRIDGE_RESET_WAIT,
            &PATCH_MAIN3060NP_SATA_BRIDGE_RESET_WAIT,
            inspect_main3060np_sata_bridge_reset_site as InspectFn,
            apply_main3060np_sata_bridge_reset_fix_in_place as ApplyFn,
        ),
        (
            EXPECTED_MAIN_3410PQ_SIZE,
            OFF_MAIN3410PQ_SATA_BRIDGE_RESET_WAIT,
            &ORIG_MAIN3410PQ_SATA_BRIDGE_RESET_WAIT,
            &PATCH_MAIN3410PQ_SATA_BRIDGE_RESET_WAIT,
            inspect_main3410pq_sata_bridge_reset_site as InspectFn,
            apply_main3410pq_sata_bridge_reset_fix_in_place as ApplyFn,
        ),
    ] {
        assert_synthetic_roundtrip_and_fail_closed(size, offset, orig, patch, inspect_fn, apply_fn);
    }

    // Wrong MAIN build size (e.g. MAIN3410PQ) must fail closed on 3060NP-specific helper.
    let mut wrong_size_main = vec![0u8; EXPECTED_MAIN_3410PQ_SIZE];
    wrong_size_main
        [OFF_MAIN3060NP_SATA_BRIDGE_RESET_WAIT..OFF_MAIN3060NP_SATA_BRIDGE_RESET_WAIT + 11]
        .copy_from_slice(&ORIG_MAIN3060NP_SATA_BRIDGE_RESET_WAIT);
    assert!(
        apply_main3060np_sata_bridge_reset_fix_in_place(
            &mut wrong_size_main,
            SataBridgeResetFixMode::Wait1000Ms
        )
        .is_err()
    );
}

#[test]
fn mn103vm_proves_main3410pq_and_main3060np_sata_reset_wait_1000ms() {
    for (site_va, patch, sleep_va) in [
        (
            MAIN_BASE_VA + OFF_MAIN3060NP_SATA_BRIDGE_RESET_WAIT as u32,
            &PATCH_MAIN3060NP_SATA_BRIDGE_RESET_WAIT,
            0x574E_6BBDu32,
        ),
        (
            MAIN_BASE_VA + OFF_MAIN3410PQ_SATA_BRIDGE_RESET_WAIT as u32,
            &PATCH_MAIN3410PQ_SATA_BRIDGE_RESET_WAIT,
            0x574D_F538u32,
        ),
    ] {
        let mut vm = Mn103Vm::new();
        let mut code_seg = vec![0xCBu8; 0x20];
        code_seg[0..11].copy_from_slice(patch);
        vm.map_segment(site_va, code_seg, false);
        vm.map_segment(sleep_va, vec![0xCB; 0x10], false);
        vm.map_segment(0x50FF_0000, vec![0u8; 0x1000], true);
        vm.sp = 0x50FF_0800;
        vm.pc = site_va;
        vm.d[0] = 0xDEAD;
        vm.d[2] = 0xA55A;
        vm.run_until(sleep_va, 16).unwrap();
        assert_eq!(vm.pc, sleep_va);
        assert_eq!(vm.d[0], 100);
        assert_eq!(vm.d[1], 0xA55A);
    }
}

#[test]
fn optional_real_workspace_binaries_roundtrip_exactly() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("firmware_and_images/extracted_partitions/frm_unpacked");
    for (rel, inspect_fn, apply_fn) in [
        (
            "prog061_dec.bin",
            inspect_prog061_sata_bridge_reset_site as InspectFn,
            apply_prog061_sata_bridge_reset_fix_in_place as ApplyFn,
        ),
        (
            "main3060np_unpacked.bin",
            inspect_main3060np_sata_bridge_reset_site as InspectFn,
            apply_main3060np_sata_bridge_reset_fix_in_place as ApplyFn,
        ),
    ] {
        let path = root.join(rel);
        if !path.is_file() {
            continue;
        }
        let orig = std::fs::read(&path).unwrap();
        let (_, orig_sha) = calculate_hashes(&orig);
        let mut work = orig;
        assert_eq!(
            inspect_fn(&work).unwrap().state,
            SATA_BRIDGE_STATE_FACTORY_2MS
        );
        apply_fn(&mut work, SataBridgeResetFixMode::Wait1000Ms).unwrap();
        assert_eq!(
            inspect_fn(&work).unwrap().state,
            SATA_BRIDGE_STATE_WAIT_1000MS
        );
        apply_fn(&mut work, SataBridgeResetFixMode::FactoryOriginal).unwrap();
        assert_eq!(calculate_hashes(&work).1, orig_sha);
    }

    let part1 = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("firmware_and_images/extracted_partitions/hdd_partition_firmware_0x02000000.bin");
    if part1.is_file() {
        let ctr = std::fs::read(&part1).unwrap();
        let unpacked = crate::crypto::unpack_extrhead(&ctr, crate::crypto::ExtrheadCryptMode::Main)
            .unwrap()
            .decompressed;
        let (_, orig_sha) = calculate_hashes(&unpacked);
        let mut work = unpacked;
        assert_eq!(
            inspect_main_sata_bridge_reset_site(&work).unwrap().state,
            SATA_BRIDGE_STATE_FACTORY_2MS
        );
        apply_main_sata_bridge_reset_fix_in_place(&mut work, SataBridgeResetFixMode::Wait1000Ms)
            .unwrap();
        assert_eq!(
            inspect_main_sata_bridge_reset_site(&work).unwrap().state,
            SATA_BRIDGE_STATE_WAIT_1000MS
        );
        apply_main_sata_bridge_reset_fix_in_place(
            &mut work,
            SataBridgeResetFixMode::FactoryOriginal,
        )
        .unwrap();
        assert_eq!(calculate_hashes(&work).1, orig_sha);
    }
}
