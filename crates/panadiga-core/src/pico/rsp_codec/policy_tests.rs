use super::encode::rsp_checksum;
use super::policy::*;

#[test]
fn blocks_lethal_mmio_and_cs0_alias_mirrors_across_capacities() {
    assert!(is_am34_lethal_mmio_address(0xC000_100C, 4));
    assert!(is_am34_lethal_mmio_address(0xC000_100A, 4));
    assert!(is_nor_write_blocked_with_policy(
        0xC000_100C,
        4,
        NorWritePolicy::UpperNorAppUnlocked
    ));
    // CS0 alias mirrors on 8 MiB flash must be blocked even when Upper NOR is unlocked
    assert!(is_nor_write_blocked_with_policy(
        0x8080_0000,
        4,
        NorWritePolicy::UpperNorAppUnlocked
    ));
    assert!(is_nor_write_blocked_with_policy(
        0x8480_0000,
        4,
        NorWritePolicy::UpperNorAppUnlocked
    ));
    // Straddle past top of 8 MiB NVRAM must be blocked
    assert!(is_nor_write_blocked_with_policy(
        0x807F_FFFC,
        8,
        NorWritePolicy::NvramOnly
    ));
    // 4 MiB flash CS0 mirror at 0x80400000 must be blocked
    assert!(is_nor_write_blocked_for_flash(
        0x8040_0000,
        4,
        4 * 1024 * 1024,
        NorWritePolicy::UpperNorAppUnlocked
    ));
}

#[test]
fn nor_policy_guards_32bit_wrap_and_16mb_upper_nor() {
    assert!(is_ipl_readonly_address(0x8400_0000, 1));
    assert!(is_critical_ipl_boot_address(0x8400_0000, 1));
    assert!(!address_overlaps_ranges(
        0xFFFF_FFFF,
        16,
        &[(0x8000_0000, 0x8004_0000)]
    ));
    assert!(is_nor_write_blocked_for_flash(
        0x8080_0000,
        4,
        16 * 1024 * 1024,
        NorWritePolicy::NvramOnly
    ));
    assert!(!is_nor_write_blocked_for_flash(
        0x80FE_0000,
        4,
        16 * 1024 * 1024,
        NorWritePolicy::NvramOnly
    ));
    // F2: 2 MiB (0x801F0000) & 4 MiB (0x803F0000) NVRAM must NOT be clamped up to 8 MiB IPL.
    assert!(is_nvram_address_for_flash(0x801F_0000, 4, 2 * 1024 * 1024));
    assert!(!is_flash_address_in_range(0x8040_0000, 4, 2 * 1024 * 1024));
    assert!(!is_nor_write_blocked_for_flash(
        0x801F_0000,
        4,
        2 * 1024 * 1024,
        NorWritePolicy::NvramOnly
    ));
    assert!(is_nor_write_blocked_for_flash(
        0x801E_FFFF,
        1,
        2 * 1024 * 1024,
        NorWritePolicy::NvramOnly
    ));
    assert!(is_nvram_address_for_flash(0x843F_0000, 4, 4 * 1024 * 1024));
    assert!(!is_nor_write_blocked_for_flash(
        0x843F_0000,
        4,
        4 * 1024 * 1024,
        NorWritePolicy::NvramOnly
    ));
    assert!(is_nor_write_blocked_for_flash(
        0x803E_FFFF,
        1,
        4 * 1024 * 1024,
        NorWritePolicy::NvramOnly
    ));
    assert!(span_wraps_u32(0xFFFF_FFF8, 16));
    assert!(!span_wraps_u32(0xFFFF_FFF0, 16));
    assert!(is_am34_lethal_mmio_address(0xDC0F_0000, 4));
    assert!(!is_am34_lethal_mmio_address(0xDC0F_0080, 4));
    assert!(is_nor_write_blocked_with_policy(
        0xFFFF_FFF8,
        16,
        NorWritePolicy::UpperNorAppUnlocked
    ));

    let mut acc = Vec::new();
    let mut pol = NorWritePolicy::NvramOnly;
    let smuggled = filter_host_rsp_tcp_stream_for_flash(
        &mut acc,
        b"+BOOTSEL\r\n$?#3fBOOTSEL\r\n$D#44BOOTSEL\r\n$M807F0000,1:ff#aa",
        8 * 1024 * 1024,
        &mut pol,
    );
    assert_eq!(smuggled.forward_to_serial, b"+$?#3f$D#44");
    assert!(smuggled.detached);
    assert!(acc.is_empty());

    // Enforce $x binary read lethal MMIO blocking, strict checksum on qPanadigaNorUnlock,
    // 0x7D-escaped '#', detach/kill relock, and 64 KiB cap.
    let mut pol2 = NorWritePolicy::NvramOnly;
    assert!(filter_host_rsp_packet(b"xC000100C,4", &mut pol2).is_some());

    let mut acc2 = Vec::new();
    let bad_csum = b"$qPanadigaNorUnlock:CONFIRM_UPPER_NOR#00";
    let r_bad = filter_host_rsp_tcp_stream(&mut acc2, bad_csum, &mut pol2);
    assert!(r_bad.forward_to_serial.is_empty());
    assert_eq!(pol2, NorWritePolicy::NvramOnly);
    assert!(!r_bad.blocked_host_replies.is_empty());

    let unlock_payload = b"qPanadigaNorUnlock:CONFIRM_UPPER_NOR";
    let unlock_csum = rsp_checksum(unlock_payload);
    let good_unlock = format!(
        "${}#{unlock_csum:02x}",
        std::str::from_utf8(unlock_payload).unwrap()
    );
    let r_ok = filter_host_rsp_tcp_stream(&mut acc2, good_unlock.as_bytes(), &mut pol2);
    assert_eq!(r_ok.forward_to_serial, good_unlock.as_bytes());
    assert_eq!(pol2, NorWritePolicy::UpperNorAppUnlocked);

    // A-15: Bad checksum on non-unlock packets ($D, $k, $qPanadigaNorLock) must be NAKed and must not clear policy
    let mut r_bad_lock_acc = Vec::new();
    let r_bad_lock = filter_host_rsp_tcp_stream(&mut r_bad_lock_acc, b"$D;1#00", &mut pol2);
    assert!(r_bad_lock.forward_to_serial.is_empty());
    assert!(!r_bad_lock.detached);
    assert_eq!(r_bad_lock.blocked_host_replies, b"-");
    assert_eq!(pol2, NorWritePolicy::UpperNorAppUnlocked);

    // Escaped 0x7D '#' inside $X write stays in-frame until real '#hh'
    let esc_payload = b"X807F0000,2:\x7d#A";
    let escaped_pkt = format!(
        "${}#{:02x}",
        String::from_utf8_lossy(esc_payload),
        rsp_checksum(esc_payload)
    );
    let r_esc = filter_host_rsp_tcp_stream(&mut acc2, escaped_pkt.as_bytes(), &mut pol2);
    assert_eq!(r_esc.forward_to_serial, escaped_pkt.as_bytes());

    // Valid-checksum $D;1 detaches AND relocks NorWritePolicy::NvramOnly
    let det_payload = b"D;1";
    let detach_ext = format!("$D;1#{:02x}", rsp_checksum(det_payload));
    let r_det = filter_host_rsp_tcp_stream(&mut acc2, detach_ext.as_bytes(), &mut pol2);
    assert!(r_det.detached);
    assert_eq!(pol2, NorWritePolicy::NvramOnly);

    // Oversized stream > MAX_RSP_ACCUM_BYTES clears accumulator and emits E05
    let big = vec![b'0'; MAX_RSP_ACCUM_BYTES + 16];
    let mut r_big_in = Vec::with_capacity(big.len() + 1);
    r_big_in.push(b'$');
    r_big_in.extend_from_slice(&big);
    let r_big = filter_host_rsp_tcp_stream(&mut acc2, &r_big_in, &mut pol2);
    assert!(acc2.is_empty());
    assert!(r_big.blocked_host_replies.starts_with(b"$E05#"));
}
