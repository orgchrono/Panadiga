//! Pure Pico P7501 bench diagnostic decoders, command allowlist guard, and A/B harness analytics.

mod ab_harness;
mod command_policy;
mod report_parsers;
mod telemetry;
mod types;

pub use ab_harness::{
    build_ab_boot_command, classify_ab_boot_log, format_ab_csv, summarize_ab_runs,
};
pub use report_parsers::{
    evaluate_live_rail_gate, parse_busdiag_report, parse_panarsp_report, parse_pincheck_report,
    parse_piologic_report, parse_status_output_report, validate_pico_ssot_contract,
};
pub use telemetry::{
    interactive_pico_command_requires_nonce, validate_interactive_pico_command,
    validate_safe_bench_command,
};
pub use types::{
    AbBootRun, AbHarnessSummary, AbModeStats, BenchStatusReport, BusDiagBenchReport,
    FORBIDDEN_BENCH_TOKENS, PanarspBenchReport, PinCheckBenchRow, PiologicBenchReport,
    SAFE_BENCH_COMMANDS,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_safe_bench_commands_and_parses_telemetry() {
        assert!(validate_safe_bench_command("PIOLOGIC 4000 JIG:350").is_ok());
        assert!(validate_safe_bench_command("FLASH_ERASE 0x807F0000").is_err());
        assert!(validate_safe_bench_command("STATUS\nERASE").is_err());

        let st = parse_status_output_report("VDD: 2.70V (OK)\r\n");
        assert_eq!(st.vdd_volts, Some(2.70));
        assert!(!st.gp26_sticky_low_suspected);

        let bus = parse_busdiag_report(
            "GP2 (Pin6): 872 trans\nGP3: 0 trans\nXRESET Release Rise Time (Hi-Z) : 20 us",
        );
        assert_eq!(bus.gp2_transitions, Some(872));
        assert!(bus.gp2_sole_active_tx);
        assert_eq!(bus.xreset_rise_us, Some(20));

        let pio = parse_piologic_report(
            "fifo_stall=NO | edges=28 | span=512000us\nNSW5V (GP3) : Transitions=0\nXRESET_rise -> first_RXD_fall: 482 us\nTXD_fall -> RXD_fall turnaround: min=120 us max=120 us",
        );
        assert_eq!(pio.edges_count, 28);
        assert_eq!(pio.reset_to_first_rxd_us, Some(482));

        let rsp = parse_panarsp_report(
            "[PANARSP] Frame: ack=+ nak=no nak0x15=yes | payload=\"DEADBEEF\" | csum=0xAA/0xAA (VALID)\n[PANARSP] PayloadHex: DEADBEEF\nPANARSP: OK (rx=14 bytes, rsp=VALID, fifo_ovf=NO)",
        );
        assert_eq!(rsp.rx_bytes, Some(14));
        assert_eq!(rsp.payload_hex.as_deref(), Some("DEADBEEF"));
        assert_eq!(rsp.checksum_ok, Some(true));
    }

    #[test]
    fn validate_interactive_pico_command_enforces_catalog_and_safety_barriers() {
        assert_eq!(
            validate_interactive_pico_command("  status ").unwrap(),
            "STATUS"
        );
        assert_eq!(
            validate_interactive_pico_command("identify").unwrap(),
            "IDENTIFY"
        );
        assert!(validate_interactive_pico_command("isolate").is_ok());
        assert!(validate_interactive_pico_command("hiz").is_ok());
        assert!(validate_interactive_pico_command("help").is_ok());
        assert!(validate_interactive_pico_command("FAST_READ 84000000 1000").is_ok());
        assert!(
            validate_interactive_pico_command("FAST_WRITE 843F0100 0000 CONFIRM_UPPER_NOR").is_ok()
        );
        assert!(validate_interactive_pico_command("FAST_ERASE 843F0000 CONFIRM_UPPER_NOR").is_ok());

        assert!(validate_interactive_pico_command("").is_err());
        assert!(validate_interactive_pico_command("STATUS\r\nPING").is_err());
        assert!(validate_interactive_pico_command("STATUS\0PING").is_err());
        assert!(validate_interactive_pico_command("RM_RF_SLASH").is_err());
        assert!(validate_interactive_pico_command("PANARSP MEM:C000100C,4").is_err());
        assert!(validate_interactive_pico_command("FAST_READ 0xC000_100C 10").is_err());
        assert!(validate_interactive_pico_command("FAST_WRITE 843F0100 0000").is_err());
        assert!(validate_interactive_pico_command("FAST_ERASE 843F0000").is_err());
        assert!(
            validate_interactive_pico_command("FAST_ERASE 84000000 CONFIRM_UPPER_NOR").is_err()
        );
        assert!(
            validate_interactive_pico_command("FAST_WRITE 84000000 0000 CONFIRM_UPPER_NOR")
                .is_err()
        );
        assert!(validate_interactive_pico_command("ERASE 80001000").is_err());

        // Hex-encoded lethal register & IPL write smuggling via UARTTXHEX / WAITTX / UARTSEND MUST be blocked
        assert!(validate_interactive_pico_command("FAST_READ 0xC000100F 4").is_err());
        assert!(validate_interactive_pico_command("UARTTXHEX 522043303030313030430D").is_err());
        assert!(
            validate_interactive_pico_command(
                "WAITTX 5000 NORMAL \"READY\" 522043303030313030450D"
            )
            .is_err()
        );
        assert!(validate_interactive_pico_command("UARTSEND E 84000000").is_err());
        assert!(
            validate_interactive_pico_command("UARTTXHEX 572038343030303030302C41410D").is_err()
        );
        assert!(validate_interactive_pico_command("UARTTXHEX 3F0D").is_ok());
        assert!(validate_interactive_pico_command("UARTSEND R 847F0000,10").is_ok());

        // Multi-byte / large span lethal MMIO overlap checks (must never clamp down to 4 bytes)
        assert!(validate_interactive_pico_command("FAST_READ 0xC0000000 0x2000").is_err());
        assert!(validate_interactive_pico_command("DUMP 0xC0000000 0x10000").is_err());
        assert!(validate_interactive_pico_command("FAST_READ 0xC0001008 8").is_err());
        assert!(validate_safe_bench_command("DUMP 0xC0000000 0x10000").is_err());

        // Interactive nonce requirement gate classification
        assert!(interactive_pico_command_requires_nonce(
            "FAST_WRITE 843F0100 0000 CONFIRM_UPPER_NOR"
        ));
        assert!(interactive_pico_command_requires_nonce(
            "SECTOR PATCH 843F0000 AA 55 CONFIRM_UPPER_NOR"
        ));
        assert!(interactive_pico_command_requires_nonce("BOOTSEL"));
        assert!(interactive_pico_command_requires_nonce("PAYLOAD RUN X"));
        assert!(interactive_pico_command_requires_nonce(
            "VAULT ERASE 1 CONFIRM"
        ));
        assert!(interactive_pico_command_requires_nonce(
            "EEPROM WRITE 0x50 00 AA CONFIRM"
        ));
        assert!(interactive_pico_command_requires_nonce("RECIPE SAVE X"));
        assert!(!interactive_pico_command_requires_nonce("VAULT VERIFY 1"));
        assert!(!interactive_pico_command_requires_nonce("VAULT LIST"));
        assert!(!interactive_pico_command_requires_nonce("VAULT STATUS"));
        assert!(!interactive_pico_command_requires_nonce("VAULT DUMP 1"));
        assert!(!interactive_pico_command_requires_nonce("EEPROM INFO"));
        assert!(!interactive_pico_command_requires_nonce(
            "EEPROM READ 0x50 0 16"
        ));
        assert!(!interactive_pico_command_requires_nonce("PAYLOAD LIST"));
        assert!(!interactive_pico_command_requires_nonce("PAYLOAD INFO"));
        assert!(!interactive_pico_command_requires_nonce("RECIPE"));
        assert!(!interactive_pico_command_requires_nonce("RECIPE STATUS"));
        assert!(interactive_pico_command_requires_nonce(
            "UARTSEND W 807F0000 00"
        ));
        assert!(!interactive_pico_command_requires_nonce("STATUS"));
        assert!(!interactive_pico_command_requires_nonce("ISOLATE"));
        assert!(!interactive_pico_command_requires_nonce("IRTX POWER 16 1"));
        assert!(!interactive_pico_command_requires_nonce("UARTSEND ?"));

        // A-06: MD/DM/DUMP/$m stay read-only & nonce-free while $M/RAW:M/SA0 IPL writes block
        for ro in [
            "UARTSEND MD 80000000",
            "UARTSEND DM 80000000",
            "UARTSEND DUMP 80000000",
            "PANARSP MEM:807F0000,4",
            "UARTSEND $m80000000,4#b4",
            "UARTTXHEX 246D38303030303030302C34236234",
        ] {
            let norm = validate_interactive_pico_command(ro)
                .unwrap_or_else(|e| panic!("RO '{ro}' blocked: {e}"));
            assert!(
                !interactive_pico_command_requires_nonce(&norm),
                "RO '{norm}' must not require nonce"
            );
        }
        for ipl_write in [
            "UARTSEND $M80000000,4:AA#00",
            "UARTTXHEX 244D38303030303030302C343A4141233030",
            "PANARSP RAW:M80000000,4:11",
            "FAST_WRITE SA0 00 CONFIRM_UPPER_NOR",
            "PANARSP JEDEC_ERASE:80000000",
        ] {
            assert!(
                validate_interactive_pico_command(ipl_write).is_err(),
                "IPL write '{ipl_write}' was not blocked"
            );
        }
        let fw = validate_interactive_pico_command("FAST_WRITE 807F0000 8000 CONFIRM_UPPER_NOR")
            .unwrap();
        assert!(interactive_pico_command_requires_nonce(&fw));
        let wm = validate_interactive_pico_command("UARTSEND WRITEMEM 807F0000 8000").unwrap();
        assert!(interactive_pico_command_requires_nonce(&wm));
        let nv_rsp = validate_interactive_pico_command("UARTSEND $M807F0000,1:FF#AA").unwrap();
        assert!(interactive_pico_command_requires_nonce(&nv_rsp));

        // R3 parity: unquoted WAITTX, PANARSP HEX:<hex>, DIAGWATCH directives, and sensitive verbs
        assert!(
            validate_interactive_pico_command("WAITTX 5000 NORMAL READY 522043303030313030450D")
                .is_err()
        );
        assert!(validate_interactive_pico_command("WAITTX 5000 NORMAL READY ZZZZ").is_err());
        assert!(validate_interactive_pico_command("UARTTXHEX NOT_HEX").is_err());
        assert!(validate_interactive_pico_command("PANARSP HEX:ZZZZ").is_err());
        assert!(
            validate_interactive_pico_command("PANARSP HEX:244D38303030303030302C343A4141233030")
                .is_err()
        );
        assert!(validate_safe_bench_command("PANARSP HEX:574D454D203830374630303030").is_err());
        assert!(validate_safe_bench_command("DIAGWATCH 25000 JIG:2500 WRITE:847F0000,11").is_err());
        assert!(validate_safe_bench_command("DIAGWATCH 25000 NORMAL FORMAT").is_err());
        assert!(validate_safe_bench_command("DIAGWATCH 25000 NORMAL JUMP:50400000").is_err());
        assert!(
            validate_safe_bench_command("DIAGWATCH 25000 JIG:2500 READ:847F0000,20 RELEASE")
                .is_ok()
        );
        assert!(
            validate_interactive_pico_command("DIAGWATCH 25000 JIG:2500 WRITE:80000000,11")
                .is_err()
        );
        assert!(!interactive_pico_command_requires_nonce(
            "DIAGWATCH 25000 JIG:2500 READ:847F0000,20 RELEASE"
        ));
        for gated in [
            "DIAGWATCH 25000 JIG:2500 WRITE:847F0000,11",
            "DIAGWATCH 25000 NORMAL PANAMON_TXN:1",
            "PANARSP HEX:4E4F52554E4C4F434B",
            "PANARSP NORUNLOCK",
            "BLACKBOX CLEAR",
            "BLACKBOX SNAP",
            "PROBE_CFG",
            "GDB",
            "BRIDGE 115200 PASSIVE",
            "BREAK_IN 2",
            "BOOT_PROFILE",
            "RESET",
            "JIGPIN LOW",
            "ENGAGE",
        ] {
            assert!(
                interactive_pico_command_requires_nonce(gated),
                "expected nonce required for '{gated}'"
            );
        }
        assert!(!interactive_pico_command_requires_nonce("BLACKBOX STATUS"));
        assert!(!interactive_pico_command_requires_nonce("JIGPIN HIZ"));
    }

    #[test]
    fn golden_wire_contract_matches_rust_decoders_and_gates() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let raw = std::fs::read_to_string(
            root.join("firmware/picofw/tests/golden/picofw_wire_contract.json"),
        )
        .expect("missing golden wire contract json");
        let doc: serde_json::Value = serde_json::from_str(&raw).expect("valid golden json");

        for sample in doc["status_samples"].as_array().expect("status_samples") {
            let lines: Vec<String> = sample["lines"]
                .as_array()
                .expect("lines array")
                .iter()
                .map(|v| v.as_str().expect("str").to_string())
                .collect();
            let joined = lines.join("\r\n");
            let report = parse_status_output_report(&joined);
            let exp = &sample["expected"];
            assert_eq!(report.nsw5v_high, exp["nsw5v_high"].as_bool());
            assert_eq!(report.fault_latch, exp["fault_latch"].as_bool());
            assert_eq!(report.dropouts, exp["dropouts"].as_u64().map(|n| n as u32));
            let gate = evaluate_live_rail_gate(&report);
            if exp["gate_allowed"].as_bool().expect("gate_allowed") {
                assert!(
                    gate.is_ok(),
                    "expected gate OK for {}: {gate:?}",
                    sample["name"]
                );
            } else {
                let err_msg = gate.expect_err("expected gate STOP").to_string();
                let needle = exp["gate_reason_contains"].as_str().expect("reason");
                assert!(err_msg.contains(needle), "err={err_msg} missing {needle}");
            }
        }

        for cmd in doc["safe_commands"].as_array().expect("safe_commands") {
            let s = cmd.as_str().expect("cmd str");
            assert!(
                validate_safe_bench_command(s).is_ok(),
                "safe cmd rejected: {s}"
            );
        }
        for cmd in doc["blocked_commands"]
            .as_array()
            .expect("blocked_commands")
        {
            let s = cmd.as_str().expect("cmd str");
            assert!(
                validate_safe_bench_command(s).is_err(),
                "unsafe cmd NOT blocked: {s}"
            );
        }

        for &(sym, expected_tag) in crate::constants::events::P7501_WIRE_TAGS {
            assert_eq!(doc["wire_tags"][sym].as_str(), Some(expected_tag));
        }
        for &(sym, expected_code) in crate::constants::events::P7501_RES_CODES {
            assert_eq!(doc["res_codes"][sym].as_str(), Some(expected_code));
        }
    }

    #[test]
    fn status_ssot_contract_validation_accepts_match_allows_legacy_none_and_rejects_mismatch() {
        let expected = format!("{:08X}", crate::ssot::pico_header::compute_pico_ssot_hash());
        let with_hash = parse_status_output_report(&format!(
            "[STANDBY] RXD=1 NSW5V=1 VDD=3.29V fault_latch=0 dropouts=0 ssot=0x{}\r\nPICO> ",
            expected.to_ascii_lowercase()
        ));
        assert_eq!(
            with_hash.ssot_contract_hash.as_deref(),
            Some(expected.as_str())
        );
        assert_eq!(
            validate_pico_ssot_contract(with_hash.ssot_contract_hash.as_deref(), &expected)
                .unwrap(),
            Some(expected.clone())
        );

        let legacy = parse_status_output_report(
            "[STANDBY] RXD=1 NSW5V=1 VDD=3.29V fault_latch=0 dropouts=0\r\nPICO> ",
        );
        assert_eq!(legacy.ssot_contract_hash, None);
        assert_eq!(
            validate_pico_ssot_contract(legacy.ssot_contract_hash.as_deref(), &expected).unwrap(),
            None
        );

        let mismatched = parse_status_output_report(
            "[STANDBY] RXD=1 NSW5V=1 VDD=3.29V fault_latch=0 dropouts=0 ssot=DEADBEEF\r\nPICO> ",
        );
        assert_eq!(mismatched.ssot_contract_hash.as_deref(), Some("DEADBEEF"));
        assert!(
            validate_pico_ssot_contract(mismatched.ssot_contract_hash.as_deref(), &expected)
                .is_err()
        );
    }

    #[test]
    fn live_rail_gate_rejects_nan_infinity_and_overvoltage() {
        for bad_v in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 2.49, 3.61, 5.00] {
            let mut rpt = parse_status_output_report(
                "[STANDBY] RXD=1 NSW5V=1 VDD=3.29V fault_latch=0 dropouts=0\r\nPICO> ",
            );
            rpt.vdd_volts = Some(bad_v);
            assert!(
                evaluate_live_rail_gate(&rpt).is_err(),
                "expected gate STOP for vdd={bad_v}"
            );
        }
        for bad_text in [
            "[STANDBY] RXD=1 NSW5V=1 VDD=NaNV fault_latch=0 dropouts=0\r\nPICO> ",
            "[STANDBY] RXD=1 NSW5V=1 VDD=infV fault_latch=0 dropouts=0\r\nPICO> ",
            "[STANDBY] RXD=1 NSW5V=1 VDD=5.00V fault_latch=0 dropouts=0\r\nPICO> ",
            "[STANDBY] RXD=1 NSW5V=1 VDD=3.61V fault_latch=0 dropouts=0\r\nPICO> ",
        ] {
            let rpt = parse_status_output_report(bad_text);
            assert!(
                evaluate_live_rail_gate(&rpt).is_err(),
                "expected gate STOP for raw={bad_text}"
            );
        }
        for good_text in [
            "[STANDBY] RXD=1 NSW5V=1 VDD=2.50V fault_latch=0 dropouts=0\r\nPICO> ",
            "[STANDBY] RXD=1 NSW5V=1 VDD=3.29V fault_latch=0 dropouts=0\r\nPICO> ",
            "[STANDBY] RXD=1 NSW5V=1 VDD=3.60V fault_latch=0 dropouts=0\r\nPICO> ",
        ] {
            let rpt = parse_status_output_report(good_text);
            assert!(
                evaluate_live_rail_gate(&rpt).is_ok(),
                "expected gate OK for raw={good_text}"
            );
        }
    }

    #[test]
    fn three_way_parity_blocks_cs0_aliases_straddles_and_extended_write_verbs() {
        for blocked in [
            "FAST_WRITE 80800000 04 CONFIRM_UPPER_NOR",
            "FAST_WRITE 84800000 04 CONFIRM_UPPER_NOR",
            "FAST_WRITE 807FFFF0 20 CONFIRM_UPPER_NOR",
            "UARTSEND $M8003FFF0,20:AABB",
            "UARTSEND $M807FFFF0,20:AABB",
            "UARTSEND PROG 80000000",
            "UARTSEND MEMSET 80000000 10",
            "UARTSEND BURN 84000000",
            "UARTSEND P 80000000",
        ] {
            assert!(
                validate_interactive_pico_command(blocked).is_err(),
                "expected E05 block for {blocked}"
            );
            assert!(
                interactive_pico_command_requires_nonce(blocked),
                "expected nonce requirement for {blocked}"
            );
        }
        assert!(validate_interactive_pico_command("UARTSEND $M807FFFFF,1:FF").is_ok());
        assert!(validate_interactive_pico_command("UARTSEND P 847F0000").is_ok());
    }
}
