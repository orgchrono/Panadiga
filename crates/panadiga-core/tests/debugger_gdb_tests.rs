use panadiga_core::pico::rsp_codec::{
    NorWritePolicy, build_rsp_frame, is_am34_lethal_mmio_address, is_nor_write_blocked_with_policy,
    parse_rsp_reply, rsp_checksum, verify_rsp_frame_checksum,
};

#[test]
fn test_gdb_rsp_codec_checksum_and_frame_roundtrip() {
    assert_eq!(rsp_checksum(b"qSupported"), 0x37);
    assert_eq!(rsp_checksum(b"g"), 0x67);
    assert_eq!(rsp_checksum(b"?"), 0x3f);
    assert_eq!(rsp_checksum(b"OK"), 0x9a);

    let frame = build_rsp_frame(b"qSupported", false).expect("read-only RSP build failed");
    assert_eq!(frame, b"$qSupported#37");
    assert!(verify_rsp_frame_checksum(b"qSupported", b"37"));
    assert!(!verify_rsp_frame_checksum(b"qSupported", b"zz"));
    assert!(!verify_rsp_frame_checksum(b"OK", b"9b"));

    let mut wire = Vec::from(b"+".as_slice());
    wire.extend_from_slice(&frame);
    let parsed = parse_rsp_reply(&wire, None).expect("expected parsed RSP frame");
    assert!(parsed.ack_plus);
    assert!(parsed.checksum_ok);
    assert_eq!(parsed.expected_csum, 0x37);
    assert_eq!(parsed.actual_csum, 0x37);
    assert_eq!(parsed.payload_hex, "71537570706f72746564");

    let corrupt = parse_rsp_reply(b"$OK#00", None).expect("corrupt frame still parses");
    assert!(!corrupt.checksum_ok);

    assert!(build_rsp_frame(b"M847f0000,1:ff", false).is_err());
    assert!(build_rsp_frame(b"M847f0000,1:ff", true).is_ok());
}

#[test]
fn test_gdb_rsp_am34_lethal_mmio_and_three_zone_nor_policy() {
    assert!(is_am34_lethal_mmio_address(0xC000_100C, 4));
    assert!(is_am34_lethal_mmio_address(0xDC0F_0000, 4));
    assert!(!is_am34_lethal_mmio_address(0xC000_1008, 4));

    assert!(is_nor_write_blocked_with_policy(
        0x8400_0000,
        4,
        NorWritePolicy::NvramOnly
    ));
    assert!(is_nor_write_blocked_with_policy(
        0x8404_0000,
        4,
        NorWritePolicy::NvramOnly
    ));
    assert!(!is_nor_write_blocked_with_policy(
        0x847F_0000,
        4,
        NorWritePolicy::NvramOnly
    ));

    // UpperNorAppUnlocked keeps Layer 1 Critical Boot IPL SA0..SA10 permanently locked
    assert!(is_nor_write_blocked_with_policy(
        0x8400_0100,
        4,
        NorWritePolicy::UpperNorAppUnlocked
    ));
    assert!(!is_nor_write_blocked_with_policy(
        0x8404_0000,
        4,
        NorWritePolicy::UpperNorAppUnlocked
    ));
}
