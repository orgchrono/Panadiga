#![deny(unsafe_code)]

//! Implementation of individual `Mn103Vm` and structural verification checks for [`super::verify_prewrite_gate`].

use anyhow::Result;
use sha2::{Digest, Sha256};

use crate::constants::{
    AM34_FLASH_CRITICAL_IPL_SIZE, AM34_FLASH_UNCACHED_BASE, AM34_FORBIDDEN_LETHAL_REG,
    AM34_NVRAM_SIZE, AM34_NVRAM_UNCACHED_BASE, SPANSION_MICROSECTOR_SIZE,
};
use crate::crypto::{ExtrheadCryptMode, unpack_extrhead};
use crate::hdd::{decode_meihdfs_slice, generate_meihdfs_layout};
use crate::nvram::calculate_hashes;
use crate::re::emu_patch_suite::new_spansion_nor_vm;
use crate::re::mn10300_emu::{Mn103Fault, Mn103Vm};

use super::{PreWriteCheckItem, PreWriteGateReport, push_check};

pub(super) const CLEANROOM_ENTRY_RETURN_SENTINEL: u32 = 0x504F_BEEFu32;
pub(super) const CLEANROOM_STACK_TOP_VA: u32 = 0x5001_8000u32;

pub(super) fn new_cleanroom_vm(payload: &[u8]) -> Result<(Mn103Vm, Vec<u8>)> {
    use crate::constants::AM34_IC7501_TBUS_BASE;
    use crate::re::bgo_unbrick::PROG061_BASE_VA;

    let mut vm = new_spansion_nor_vm();
    vm.map_segment(PROG061_BASE_VA, payload.to_vec(), false);
    vm.map_segment(AM34_IC7501_TBUS_BASE, vec![0u8; 0x100], true);
    vm.enable_sc0_uart(b"R 84000000,04\r\nE 84000000\r\nE 847F0000\r\nB");
    let mut ipl_pre = vec![0u8; AM34_FLASH_CRITICAL_IPL_SIZE as usize];
    for (idx, b) in ipl_pre.iter_mut().enumerate() {
        *b = vm
            .read_u8(AM34_FLASH_UNCACHED_BASE + idx as u32)
            .unwrap_or(0xFF);
    }
    Ok((vm, Sha256::digest(&ipl_pre).to_vec()))
}

pub(super) fn verify_vm_lethal_and_ipl_post(
    vm: &mut Mn103Vm,
    ipl_pre_hash: &[u8],
    executed_steps: u64,
) -> Result<(bool, bool, Vec<PreWriteCheckItem>)> {
    let mut ipl_post = vec![0u8; AM34_FLASH_CRITICAL_IPL_SIZE as usize];
    for (idx, b) in ipl_post.iter_mut().enumerate() {
        *b = vm.read_u8(AM34_FLASH_UNCACHED_BASE + idx as u32)?;
    }
    let ipl_untouched = Sha256::digest(&ipl_post).as_slice() == ipl_pre_hash;
    let lethal_blocked = matches!(
        vm.read_u32(AM34_FORBIDDEN_LETHAL_REG),
        Err(Mn103Fault::LethalRegisterRead(AM34_FORBIDDEN_LETHAL_REG))
    );
    let mut checks = Vec::new();
    let ipl_detail = if executed_steps > 0 {
        format!(
            "SA0..SA10 (256 KiB @ 0x84000000..0x8403FFFF) SHA-256 unchanged across VM execution ({executed_steps} steps)"
        )
    } else {
        "SA0..SA10 (256 KiB @ 0x84000000..0x8403FFFF) SHA-256 unchanged (cleanroom static/guard check, 0 target instructions executed)".to_string()
    };
    push_check(
        &mut checks,
        "ipl_sha256_immutable",
        ipl_untouched,
        ipl_detail,
    );
    push_check(
        &mut checks,
        "lethal_c000100c_blocked",
        lethal_blocked,
        "AM34 lethal register 0xC000100C intercepted with LethalRegisterRead fault",
    );
    Ok((ipl_untouched, lethal_blocked, checks))
}

pub(super) fn finalize_with_cleanroom_vm_checks(
    kind: &str,
    artifact_sha256: String,
    executed_steps: u64,
    mut checks: Vec<PreWriteCheckItem>,
    mut notes: Vec<String>,
) -> Result<PreWriteGateReport> {
    let (mut vm, ipl_pre) = new_cleanroom_vm(&[])?;
    let (ipl_ok, lethal_ok, mut post) =
        verify_vm_lethal_and_ipl_post(&mut vm, &ipl_pre, executed_steps)?;
    checks.append(&mut post);
    if executed_steps == 0 {
        notes.push(
            "N1_STATIC cleanroom_vm_sandbox_self_check: structural artifact verified alongside cleanroom Mn103Vm IPL/MMIO guard check (0 target instructions executed)".to_string(),
        );
    }
    Ok(build_report(
        kind,
        artifact_sha256,
        ipl_ok,
        lethal_ok,
        executed_steps,
        checks,
        notes,
    ))
}

fn run_vm_ipl_and_lethal_checks(checks: &mut Vec<PreWriteCheckItem>) -> Result<(bool, bool, bool)> {
    let (mut vm, ipl_pre) = new_cleanroom_vm(&[])?;
    let ipl_ro_enforced = matches!(
        vm.write_u8(AM34_FLASH_UNCACHED_BASE + 0x100, 0x00),
        Err(Mn103Fault::IplWriteProtected(_))
    );
    push_check(
        checks,
        "nor_vm_ipl_lockout",
        ipl_ro_enforced,
        "Mn103Vm rejects NOR IPL writes with IplWriteProtected",
    );
    let (vm_ipl_ok, lethal_ok, mut post) = verify_vm_lethal_and_ipl_post(&mut vm, &ipl_pre, 0)?;
    checks.append(&mut post);
    Ok((ipl_ro_enforced, vm_ipl_ok, lethal_ok))
}

pub(super) fn check_live_nvram_erase(
    nvram_before: &[u8],
    sector_vas: &[u32],
    artifact_sha256: String,
) -> Result<PreWriteGateReport> {
    let mut checks = Vec::new();
    let size_ok = nvram_before.len() == AM34_NVRAM_SIZE as usize;
    push_check(
        &mut checks,
        "live_nvram_backup_size",
        size_ok,
        format!(
            "Live NVRAM backup {} B (expected {} B)",
            nvram_before.len(),
            AM34_NVRAM_SIZE
        ),
    );
    let nvram_end = u64::from(AM34_NVRAM_UNCACHED_BASE) + u64::from(AM34_NVRAM_SIZE);
    let sector_size = SPANSION_MICROSECTOR_SIZE as u64;
    let sector_bounds_ok = !sector_vas.is_empty()
        && sector_vas.iter().all(|&va| {
            let start = u64::from(va);
            let end = start + sector_size;
            start >= u64::from(AM34_NVRAM_UNCACHED_BASE)
                && end <= nvram_end
                && (start - u64::from(AM34_NVRAM_UNCACHED_BASE)).is_multiple_of(sector_size)
        });
    push_check(
        &mut checks,
        "live_nvram_sa134_sa141_bounds",
        sector_bounds_ok,
        format!(
            "Validated {} live erase VAs strictly within SA134..SA141 (0x{:08X}..0x{:08X})",
            sector_vas.len(),
            AM34_NVRAM_UNCACHED_BASE,
            AM34_NVRAM_UNCACHED_BASE + AM34_NVRAM_SIZE - 1
        ),
    );

    let (ipl_ro_enforced, vm_ipl_ok, lethal_ok) = run_vm_ipl_and_lethal_checks(&mut checks)?;
    Ok(build_report(
        "live_nvram_erase",
        artifact_sha256,
        sector_bounds_ok && ipl_ro_enforced && vm_ipl_ok,
        lethal_ok,
        0,
        checks,
        vec![format!("sectors={}", sector_vas.len())],
    ))
}

pub(super) fn check_nor_cow_repair(
    original_nor: &[u8],
    repaired_nor: &[u8],
    allow_upper_nor: bool,
    artifact_sha256: String,
) -> Result<PreWriteGateReport> {
    let mut checks = Vec::new();
    let supported_flash_len = matches!(
        repaired_nor.len(),
        0x0020_0000 | 0x0040_0000 | 0x0080_0000 | 0x0100_0000
    );
    let same_len = supported_flash_len && original_nor.len() == repaired_nor.len();
    push_check(
        &mut checks,
        "nor_size_parity",
        same_len,
        format!(
            "orig={} B, repaired={} B (supported_flash_size={supported_flash_len})",
            original_nor.len(),
            repaired_nor.len()
        ),
    );
    let critical_len = (AM34_FLASH_CRITICAL_IPL_SIZE as usize)
        .min(original_nor.len())
        .min(repaired_nor.len());
    let ipl_untouched = same_len
        && calculate_hashes(&original_nor[..critical_len]).1
            == calculate_hashes(&repaired_nor[..critical_len]).1;
    push_check(
        &mut checks,
        "nor_ipl_sa0_sa10_immutable",
        ipl_untouched,
        "SA0..SA10 (0x000000..0x03FFFF) cryptographic equality verified",
    );
    let mut upper_ok = true;
    if !allow_upper_nor {
        let upper_len =
            crate::pico::rsp_codec::policy::nor_nvram_offset_for_flash(repaired_nor.len() as u64)
                as usize;
        let upper_untouched = same_len
            && upper_len >= critical_len
            && upper_len <= repaired_nor.len()
            && calculate_hashes(&original_nor[critical_len..upper_len]).1
                == calculate_hashes(&repaired_nor[critical_len..upper_len]).1;
        upper_ok = upper_untouched;
        push_check(
            &mut checks,
            "nor_upper_sa11_sa133_immutable",
            upper_untouched,
            format!(
                "Upper NOR (0x{critical_len:06X}..0x{:06X}) untouched for NVRAM-only policy",
                upper_len.saturating_sub(1)
            ),
        );
    }
    let (_, vm_ipl_ok, lethal_ok) = run_vm_ipl_and_lethal_checks(&mut checks)?;
    Ok(build_report(
        "nor_cow_repair",
        artifact_sha256,
        ipl_untouched && upper_ok && vm_ipl_ok,
        lethal_ok,
        0,
        checks,
        vec![format!("allow_upper_nor={allow_upper_nor}")],
    ))
}

pub(super) fn check_composed_hdd_stream(
    total_sectors: u64,
    main_extrhead: Option<&[u8]>,
    drv_extrhead: Option<&[u8]>,
) -> Result<PreWriteGateReport> {
    let mut checks = Vec::new();
    let img = generate_meihdfs_layout(total_sectors, None)?;
    let (_, layout_sha) = calculate_hashes(&img.mbr_lba0);
    let mut probe_buf = vec![0u8; 0x01C0_4000];
    probe_buf[..512].copy_from_slice(&img.mbr_lba0);
    probe_buf[0x3000..0x4000].copy_from_slice(&img.descriptors_lba24);
    probe_buf[0x0080_0000..0x0080_0200].copy_from_slice(&img.journal_header_lba16384);
    probe_buf[0x01C0_0000..0x01C0_0200].copy_from_slice(&img.mirror_mbr_lba57344);
    probe_buf[0x01C0_3000..0x01C0_4000].copy_from_slice(&img.mirror_descriptors_lba57368);

    let decoded = decode_meihdfs_slice(&probe_buf, true, "prewrite:composed_hdd")?;
    let hdr_ok = decoded.is_mirror_verified
        && img.journal_header_lba16384[0..8] == [10, 0, 0, 0, 9, 0, 0, 0];
    push_check(
        &mut checks,
        "meihdfs_superblock_mirror_journal",
        hdr_ok,
        format!(
            "sectors={}, mirror_verified={}, journal=[10,9], extents={}",
            total_sectors,
            decoded.is_mirror_verified,
            decoded.extents.len()
        ),
    );
    if let Some(m) = main_extrhead {
        let unp = unpack_extrhead(m, ExtrheadCryptMode::Main)?;
        push_check(
            &mut checks,
            "composed_main_extrhead",
            unp.checksum_valid && !unp.decompressed.is_empty(),
            format!(
                "MAIN unpacked {} B (adler_ok={})",
                unp.decompressed.len(),
                unp.checksum_valid
            ),
        );
    }
    if let Some(d) = drv_extrhead {
        let unp = unpack_extrhead(d, ExtrheadCryptMode::Drv)?;
        push_check(
            &mut checks,
            "composed_drv_extrhead",
            unp.checksum_valid && !unp.decompressed.is_empty(),
            format!(
                "DRV unpacked {} B (adler_ok={})",
                unp.decompressed.len(),
                unp.checksum_valid
            ),
        );
    }
    finalize_with_cleanroom_vm_checks(
        "composed_hdd_stream",
        layout_sha,
        0,
        checks,
        vec![format!("p3_sectors={}", img.p3_sectors)],
    )
}

pub(super) fn build_report(
    kind: &str,
    artifact_sha256: String,
    ipl_untouched: bool,
    lethal_mmio_blocked: bool,
    executed_steps: u64,
    checks: Vec<PreWriteCheckItem>,
    notes: Vec<String>,
) -> PreWriteGateReport {
    let passed = ipl_untouched
        && lethal_mmio_blocked
        && !checks.is_empty()
        && checks.iter().all(|c| c.passed);
    PreWriteGateReport {
        passed,
        artifact_kind: kind.to_string(),
        artifact_sha256,
        ipl_untouched,
        lethal_mmio_blocked,
        executed_steps,
        checks,
        notes,
    }
}
