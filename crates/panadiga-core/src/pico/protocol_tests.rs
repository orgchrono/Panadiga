use crate::pico::protocol::{
    PicoWireMessage, parse_boot_class_line, parse_evt_line, parse_ident_line, parse_prog_line,
    parse_push_frame_line, parse_res_line, parse_tbus_audit_line, parse_wire_line,
};

#[test]
fn parses_ident_frame_with_quoted_loader_and_hw() {
    let raw = "@P7501_IDENT vdd_mv=3295 nsw5v=1 elec=AWAKE_READY loader=\"Loader ver0.61\" jedec=0x0001227E flash=S29JL064H ipl_crc32=0xA5B6C7D8 hw=\"VEP79138\" tv=PAL/NTSC state=READY model=DMR-EH55 tier=VERIFIED_BANNER caps=0x07 ssot=1234ABCD\nIDENTIFY: OK";
    let ident = parse_ident_line(raw).expect("valid @P7501_IDENT");
    assert_eq!(ident.vdd_mv, 3295);
    assert!(ident.nsw5v);
    assert_eq!(ident.loader, "Loader ver0.61");
    assert_eq!(ident.jedec, 0x0001_227E);
    assert_eq!(ident.flash, "S29JL064H");
    assert_eq!(ident.ipl_crc32, 0xA5B6_C7D8);
    assert_eq!(ident.hw, "VEP79138");
    assert_eq!(ident.model, "DMR-EH55");
    assert_eq!(ident.caps, 0x07);
    assert_eq!(ident.nvram_base_hex().as_deref(), Some("0x807F0000"));
}

#[test]
fn resolves_nvram_base_via_ssot_and_fails_closed_for_readonly_targets() {
    let es35v = parse_ident_line(
        "@P7501_IDENT vdd_mv=3295 nsw5v=1 loader=\"ver0.18\" flash=S29JL064H model=DMR-ES35V",
    )
    .expect("es35v ident");
    assert_eq!(es35v.nvram_base_hex().as_deref(), Some("0x807F0000"));

    let ez485v =
        parse_ident_line("@P7501_IDENT vdd_mv=3295 nsw5v=1 flash=MX29LV320B model=DMR-EZ485V")
            .expect("ez485v ident");
    assert_eq!(ez485v.nvram_base_hex(), None);

    let es10 = parse_ident_line("@P7501_IDENT vdd_mv=3295 nsw5v=1 flash=MR27V802 model=DMR-ES10")
        .expect("es10 ident");
    assert_eq!(es10.nvram_base_hex(), None);

    let custom_16m =
        parse_ident_line("@P7501_IDENT vdd_mv=3295 nsw5v=1 flash=S29GL128N model=UNKNOWN-16M")
            .expect("16m ident");
    assert_eq!(custom_16m.nvram_base_hex().as_deref(), Some("0x80FE0000"));
}

#[test]
fn parses_prog_evt_and_res_frames() {
    let p = parse_prog_line("@PROG step=2/3 msg=WRITE_P2_VAULT_SLOT_1").expect("prog");
    assert_eq!(p.step, 2);
    assert_eq!(p.total, 3);
    assert_eq!(p.msg, "WRITE_P2_VAULT_SLOT_1");

    let e = parse_evt_line("@EVT kind=SDS_TRIG trig=91006 clk=12840").expect("evt");
    assert_eq!(e.kind, "SDS_TRIG");
    assert_eq!(e.fields.get("trig").map(String::as_str), Some("91006"));

    let r = parse_res_line("@P7501_RES cmd=JOB status=ERR code=E05 elapsed_us=412").expect("res");
    assert_eq!(r.cmd, "JOB");
    assert!(!r.is_ok());
    assert_eq!(r.code, "E05");
    assert_eq!(r.elapsed_us, 412);
}

#[test]
fn parses_boot_class_and_tbus_audit_frames() {
    let bc_line = "@P7501_BOOT_CLASS verdict=FPC_IC7501_MISMATCH build=3410PQ hdd_autoboot=1 avout_ok=0 vmute0=0 ntsc=1 rsv_ok=1 hdd_fail=3 bgo_err=0 fpc_err=29 fpc_to=9 iic_err=1 odd_err=0 op7f_cnt=2 op7f=A9,F9";
    let ta_line = "@P7501_TBUS_AUDIT frames=7 br_rejected=2 nak7f=1 ops=A9,F9";
    let bc = parse_boot_class_line(bc_line).expect("boot class");
    assert_eq!(bc.verdict, "FPC_IC7501_MISMATCH");
    assert_eq!(bc.build, "3410PQ");
    assert!(bc.hdd_autoboot && !bc.avout_ok && bc.ntsc);
    assert_eq!(bc.fpc_err, 29);
    assert_eq!(bc.op7f, vec!["A9", "F9"]);
    assert!(matches!(
        parse_wire_line(bc_line),
        Some(PicoWireMessage::BootClass(_))
    ));

    let ta = parse_tbus_audit_line(ta_line).expect("tbus audit");
    assert_eq!(ta.frames, 7);
    assert_eq!(ta.br_rejected, 2);
    assert_eq!(ta.nak7f, 1);
    assert_eq!(ta.ops, vec!["A9", "F9"]);
    assert!(matches!(
        parse_wire_line(ta_line),
        Some(PicoWireMessage::TbusAudit(_))
    ));
}

#[test]
fn parses_push_frame_and_tagged_kv_envelopes() {
    let frame_line = "@P7501_FRAME seq=42 ts_us=1234567 type=MMIO len=36 crc32=A1B2C3D4 reg=AIOF_VMOD val=0x00008020";
    let frame = parse_push_frame_line(frame_line).expect("push frame");
    assert_eq!(frame.seq, 42);
    assert_eq!(frame.ts_us, 1_234_567);
    assert_eq!(frame.frame_type, "MMIO");
    assert_eq!(frame.len, 36);
    assert_eq!(frame.crc32, 0xA1B2_C3D4);
    assert_eq!(frame.payload, "reg=AIOF_VMOD val=0x00008020");
    assert!(matches!(
        parse_wire_line(frame_line),
        Some(PicoWireMessage::PushFrame(_))
    ));

    for line in [
        "@P7501_HOTPLUG event=ONLINE_AWAKE vdd_mv=3260 nsw5v=1 recoveries=2",
        "@P7501_LIVE_MAP mode=FULL bus=PANAMON1 frames=19 crc_err=0",
        "@P7501_DIAG_DEEP hw=M6930LB market=PL(0x04) cav=N/PAL avsel=8/1 gui=6 avin_iic=0:0x0@3756",
        "@P7501_GPS_ENV build=3060NP hw=M6930LB cal=0x03 affine=1 delta=0",
        "@P7501_ROUTE dom=VIDEO target=0x88000000 payload=video_mmio_dump guard=ALLOW next=PAYLOAD_RUN",
        "@P7501_XRAY max_stage=S10_VFD_VV fault_stage=NONE stages_mask=0x07FF events=12 errors=0",
        "@P7501_SURG op=LOG entries=2 cursor=2 undo=2 redo=0",
    ] {
        assert!(matches!(
            parse_wire_line(line),
            Some(PicoWireMessage::TaggedKv(_))
        ));
    }
}
