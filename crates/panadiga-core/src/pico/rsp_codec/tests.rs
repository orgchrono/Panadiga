//! Unit tests for `pico::rsp_codec` guards, binary `$x` escaping, and register decoding.

use super::*;
use crate::constants::{AM34_FLASH_BASE, AM34_FLASH_CRITICAL_IPL_SIZE, AM34_FLASH_UNCACHED_BASE};
use policy::is_nor_write_blocked_for_flash;

#[test]
fn rsp_guard_binary_x_and_register_decoding_work() {
    assert!(is_ipl_readonly_address(0x8400_0000, 4));
    assert!(!is_ipl_readonly_address(0x847F_0000, 4));
    assert!(build_rsp_frame(b"M51800000,4:01020304", false).is_err());
    assert!(build_rsp_write_frame(0x8000_0000, &[0, 1], false).is_err());
    assert!(build_rsp_write_frame(0x847E_FFF8, &[0; 16], false).is_err());

    let x_frame = build_rsp_write_frame(0x847F_0000, b"}#$*", true).unwrap();
    let parsed = parse_rsp_reply(&x_frame, None).unwrap();
    assert!(parsed.checksum_ok);
    let decoded = hex::decode(&parsed.payload_hex).unwrap();
    assert!(decoded.starts_with(b"X847f0000,4:"));

    let mut raw_g = Vec::with_capacity(G_REGISTER_BYTES);
    for i in 0..28u32 {
        let v = match i {
            25 => 0xAA00_0064,
            26 => 0xBB00_0068,
            27 => 0xCC00_006C,
            _ => 0x1000 + i,
        };
        raw_g.extend_from_slice(&v.to_le_bytes());
    }
    let regs = decode_mn103s_g_registers(hex::encode(raw_g).as_bytes()).unwrap();
    assert_eq!(regs.get("w25"), Some(&0xAA00_0064));
    assert_eq!(regs.get("w27"), Some(&0xCC00_006C));
    assert!(decode_mn103s_g_registers(b"0000").is_err());
}

#[test]
fn nor_write_policy_unlocks_upper_app_while_keeping_critical_ipl_locked() {
    assert_eq!(NorWritePolicy::default(), NorWritePolicy::NvramOnly);
    assert_eq!(
        CRITICAL_IPL_BOOT_RANGES,
        [(0x8000_0000, 0x8004_0000), (0x8400_0000, 0x8404_0000)]
    );

    for &(addr, len) in &[
        (0x8000_0000u32, 4usize),
        (0x8003_FFFC, 4),
        (0x8003_FFFE, 4),
        (0x8400_0000, 4),
        (0x8403_FFFF, 1),
    ] {
        assert!(is_critical_ipl_boot_address(addr, len));
        assert!(is_nor_write_blocked_with_policy(
            addr,
            len,
            NorWritePolicy::NvramOnly
        ));
        assert!(is_nor_write_blocked_with_policy(
            addr,
            len,
            NorWritePolicy::UpperNorAppUnlocked
        ));
        assert!(
            build_rsp_write_frame_with_policy(
                addr,
                &[0x11, 0x22, 0x33, 0x44][..len],
                false,
                NorWritePolicy::UpperNorAppUnlocked
            )
            .is_err()
        );
    }

    for &upper_addr in &[0x8004_0000u32, 0x8420_0000, 0x8440_0000, 0x807E_FFFC] {
        assert!(!is_critical_ipl_boot_address(upper_addr, 4));
        assert!(is_nor_write_blocked_with_policy(
            upper_addr,
            4,
            NorWritePolicy::NvramOnly
        ));
        assert!(!is_nor_write_blocked_with_policy(
            upper_addr,
            4,
            NorWritePolicy::UpperNorAppUnlocked
        ));
        assert!(
            build_rsp_write_frame_with_policy(
                upper_addr,
                b"\xDE\xAD\xBE\xEF",
                false,
                NorWritePolicy::NvramOnly
            )
            .is_err()
        );
        let unlocked_frame = build_rsp_write_frame_with_policy(
            upper_addr,
            b"\xDE\xAD\xBE\xEF",
            false,
            NorWritePolicy::UpperNorAppUnlocked,
        )
        .unwrap();
        let parsed = parse_rsp_reply(&unlocked_frame, None).unwrap();
        assert!(parsed.checksum_ok);
    }

    let unlock = build_nor_unlock_frame();
    let unlock_parsed = parse_rsp_reply(&unlock, None).unwrap();
    assert!(unlock_parsed.checksum_ok);
    assert_eq!(
        hex::decode(&unlock_parsed.payload_hex).unwrap(),
        b"qPanadigaNorUnlock:CONFIRM_UPPER_NOR"
    );

    let lock = build_nor_lock_frame();
    let lock_parsed = parse_rsp_reply(&lock, None).unwrap();
    assert!(lock_parsed.checksum_ok);
    assert_eq!(
        hex::decode(&lock_parsed.payload_hex).unwrap(),
        b"qPanadigaNorLock"
    );
}

#[test]
fn policy_boundaries_match_c11_bus_gate_across_all_capacities() {
    let capacities = [
        2u64 * 1024 * 1024,
        4 * 1024 * 1024,
        8 * 1024 * 1024,
        16 * 1024 * 1024,
    ];
    for flash_bytes in capacities {
        let nvram_sz: u32 = if flash_bytes >= 16 * 1024 * 1024 {
            128 * 1024
        } else {
            64 * 1024
        };
        let flash_u32 = flash_bytes as u32;
        let nvram_off = flash_u32 - nvram_sz;
        for base in [AM34_FLASH_BASE, AM34_FLASH_UNCACHED_BASE] {
            // Permanent IPL Layer 1 (256 KiB) always blocked regardless of policy
            assert!(is_nor_write_blocked_for_flash(
                base,
                4,
                flash_bytes,
                NorWritePolicy::UpperNorAppUnlocked
            ));
            assert!(is_nor_write_blocked_for_flash(
                base + AM34_FLASH_CRITICAL_IPL_SIZE - 2,
                4,
                flash_bytes,
                NorWritePolicy::UpperNorAppUnlocked
            ));
            // Upper NOR boundary blocked in NvramOnly, allowed when UpperNorAppUnlocked
            assert!(is_nor_write_blocked_for_flash(
                base + AM34_FLASH_CRITICAL_IPL_SIZE,
                4,
                flash_bytes,
                NorWritePolicy::NvramOnly
            ));
            assert!(!is_nor_write_blocked_for_flash(
                base + AM34_FLASH_CRITICAL_IPL_SIZE,
                4,
                flash_bytes,
                NorWritePolicy::UpperNorAppUnlocked
            ));
            // Exact byte before NVRAM straddling into NVRAM must be blocked under NvramOnly
            assert!(is_nor_write_blocked_for_flash(
                base + nvram_off - 1,
                2,
                flash_bytes,
                NorWritePolicy::NvramOnly
            ));
            // NVRAM window allowed even under NvramOnly
            assert!(!is_nor_write_blocked_for_flash(
                base + nvram_off,
                4,
                flash_bytes,
                NorWritePolicy::NvramOnly
            ));
            // End-of-flash straddle into CS0 alias mirror MUST be blocked even unlocked
            assert!(is_nor_write_blocked_for_flash(
                base + flash_u32 - 2,
                4,
                flash_bytes,
                NorWritePolicy::UpperNorAppUnlocked
            ));
            // CS0 alias mirror beyond flash_bytes MUST be blocked
            assert!(is_nor_write_blocked_for_flash(
                base + flash_u32,
                4,
                flash_bytes,
                NorWritePolicy::UpperNorAppUnlocked
            ));
        }
        // Lethal MMIO 0xC000100C..0xC000100F always blocked even with UpperNorAppUnlocked
        for addr in [0xC000_100Au32, 0xC000_100C, 0xC000_100F] {
            assert!(is_nor_write_blocked_for_flash(
                addr,
                4,
                flash_bytes,
                NorWritePolicy::UpperNorAppUnlocked
            ));
        }
        // SDRAM target RAM outside CS0 / lethal MMIO allowed
        assert!(!is_nor_write_blocked_for_flash(
            0x9040_0000,
            4,
            flash_bytes,
            NorWritePolicy::NvramOnly
        ));
        assert!(!is_nor_write_blocked_for_flash(
            0x0000_0000,
            4,
            flash_bytes,
            NorWritePolicy::NvramOnly
        ));
    }
}

#[test]
fn loopback_socket_validation_and_host_rsp_filter_enforce_barriers() {
    assert!(parse_loopback_socket_addr("127.0.0.1:3333").is_ok());
    assert!(parse_loopback_socket_addr("[::1]:3333").is_ok());
    assert!(parse_loopback_socket_addr("0.0.0.0:3333").is_err());
    assert!(parse_loopback_socket_addr("192.168.1.10:3333").is_err());
    assert!(parse_loopback_socket_addr("[::]:3333").is_err());

    let mut pol = NorWritePolicy::NvramOnly;
    // Lethal MMIO read/write blocked
    assert!(filter_host_rsp_packet(b"mC000100C,4", &mut pol).is_some());
    assert!(filter_host_rsp_packet(b"MC000100C,4:00000000", &mut pol).is_some());
    // Layer 1 IPL blocked permanently; Upper NOR blocked until explicit unlock
    assert!(filter_host_rsp_packet(b"M84000000,4:aaaaaaaa", &mut pol).is_some());
    assert!(filter_host_rsp_packet(b"M84130000,4:aaaaaaaa", &mut pol).is_some());
    assert!(filter_host_rsp_packet(b"vFlashErase:84000000,10000", &mut pol).is_some());
    // NVRAM allowed in default policy
    assert!(filter_host_rsp_packet(b"M847F0000,4:ffffffff", &mut pol).is_none());

    // Unlock permits Upper NOR but keeps SA0..SA10 and lethal MMIO blocked
    assert!(filter_host_rsp_packet(b"qPanadigaNorUnlock:CONFIRM_UPPER_NOR", &mut pol).is_none());
    assert_eq!(pol, NorWritePolicy::UpperNorAppUnlocked);
    assert!(filter_host_rsp_packet(b"M84130000,4:aaaaaaaa", &mut pol).is_none());
    assert!(filter_host_rsp_packet(b"M84000000,4:aaaaaaaa", &mut pol).is_some());
    assert!(filter_host_rsp_packet(b"qPanadigaNorLock", &mut pol).is_none());
    assert_eq!(pol, NorWritePolicy::NvramOnly);

    // Split chunk streaming holds incomplete frame and strips blocked frame cleanly
    let mut acc = Vec::new();
    let bad_mmio = format!("+$mC000100C,4#{:02x}", rsp_checksum(b"mC000100C,4"));
    let split_at = bad_mmio.len() - 4;
    let r1 = filter_host_rsp_tcp_stream(&mut acc, &bad_mmio.as_bytes()[..split_at], &mut pol);
    assert_eq!(r1.forward_to_serial, b"+");
    assert!(r1.blocked_host_replies.is_empty());
    let mut second_chunk = bad_mmio.as_bytes()[split_at..].to_vec();
    second_chunk.extend_from_slice(b"$g#67");
    let r2 = filter_host_rsp_tcp_stream(&mut acc, &second_chunk, &mut pol);
    assert_eq!(r2.forward_to_serial, b"$g#67");
    assert_eq!(r2.blocked_host_replies, b"+$E05#aa");
}

#[test]
fn host_rsp_policy_and_memory_map_adapt_to_4mb_and_16mb_flash_sizes() {
    let map_4m = build_am34_gdb_memory_map_xml_for_flash(4 * 1024 * 1024, false, true);
    assert!(map_4m.contains("start=\"0x80000000\" length=\"0x003F0000\""));
    assert!(map_4m.contains("start=\"0x803F0000\" length=\"0x00010000\""));

    let map_16m = build_am34_gdb_memory_map_xml_for_flash(16 * 1024 * 1024, true, false);
    assert!(map_16m.contains("start=\"0x80000000\" length=\"0x00FE0000\""));
    assert!(map_16m.contains("start=\"0x80FE0000\" length=\"0x00020000\""));

    let mut pol4 = NorWritePolicy::NvramOnly;
    // On 4 MiB flash, 0x803F0000 is valid NVRAM, while 0x80400000 is CS0 alias (blocked even unlocked)
    assert!(
        filter_host_rsp_packet_for_flash(b"M803F0000,4:ffffffff", 4 * 1024 * 1024, &mut pol4)
            .is_none()
    );
    assert!(
        filter_host_rsp_packet_for_flash(
            b"qPanadigaNorUnlock:CONFIRM_UPPER_NOR",
            4 * 1024 * 1024,
            &mut pol4
        )
        .is_none()
    );
    assert!(
        filter_host_rsp_packet_for_flash(b"M80400000,4:ffffffff", 4 * 1024 * 1024, &mut pol4)
            .is_some()
    );

    let mut pol16 = NorWritePolicy::NvramOnly;
    // On 16 MiB flash, 0x807F0000 is STILL Upper NOR (blocked under NvramOnly), while 0x80FE0000 is NVRAM
    assert!(
        filter_host_rsp_packet_for_flash(b"M807F0000,4:ffffffff", 16 * 1024 * 1024, &mut pol16)
            .is_some()
    );
    assert!(
        filter_host_rsp_packet_for_flash(b"M80FE0000,4:ffffffff", 16 * 1024 * 1024, &mut pol16)
            .is_none()
    );

    let mut acc = Vec::new();
    let f_upper = format!(
        "$M807F0000,4:ffffffff#{:02x}",
        rsp_checksum(b"M807F0000,4:ffffffff")
    );
    let f_nvram = format!(
        "$M80FE0000,4:ffffffff#{:02x}",
        rsp_checksum(b"M80FE0000,4:ffffffff")
    );
    let mut combined = f_upper.into_bytes();
    combined.extend_from_slice(f_nvram.as_bytes());
    let res16 =
        filter_host_rsp_tcp_stream_for_flash(&mut acc, &combined, 16 * 1024 * 1024, &mut pol16);
    assert_eq!(res16.blocked_host_replies, b"+$E05#aa");
    assert_eq!(res16.forward_to_serial, f_nvram.as_bytes());

    assert!(
        filter_host_rsp_packet_for_flash(b"qRcmd,70696e67", 8 * 1024 * 1024, &mut pol16).is_some()
    );
    assert!(filter_host_rsp_packet_for_flash(b"qRcmd", 8 * 1024 * 1024, &mut pol16).is_some());
}

#[test]
fn typed_rsp_codec_errors_downcast_cleanly() {
    let e05 = decode_rsp_hex_memory(b"E05").unwrap_err();
    assert!(matches!(
        e05.downcast_ref::<RspCodecError>(),
        Some(RspCodecError::TargetError { code, .. }) if code == "E05"
    ));

    let odd_hex = decode_rsp_hex_memory(b"abc").unwrap_err();
    assert_eq!(
        odd_hex.downcast_ref::<RspCodecError>(),
        Some(&RspCodecError::InvalidHexLength { len: 3 })
    );

    let short_g = decode_mn103s_g_registers(b"00112233").unwrap_err();
    assert_eq!(
        short_g.downcast_ref::<RspCodecError>(),
        Some(&RspCodecError::InvalidRegisterFrameSize {
            expected: G_REGISTER_BYTES,
            actual: 4
        })
    );
}
