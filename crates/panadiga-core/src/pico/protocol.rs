//! Thin-Host Structured `@PICO_*` (and legacy `@P7501_*`) Wire Protocol Parser
//! (`@PICO_IDENT`, `@PROG`, `@EVT`, `@PICO_RES`).
//!
//! Decodes deterministic single-line key=value frames emitted by PicoFW
//! without regex dependencies or multi-line heuristics.

use std::collections::BTreeMap;

pub use super::protocol_types::{
    PicoBootClassFrame, PicoEventFrame, PicoIdentFrame, PicoProgressEvent, PicoPushFrame,
    PicoResultFrame, PicoTaggedKvFrame, PicoTbusAuditFrame, PicoWireMessage,
};

/// Tokenizes `key=value` pairs supporting double-quoted values with spaces (`loader="Loader ver0.61"`).
#[must_use]
pub fn parse_kv_tokens(rest: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let bytes = rest.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    while i < len {
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len {
            break;
        }
        let key_start = i;
        while i < len && bytes[i] != b'=' && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len || bytes[i] != b'=' {
            while i < len && !bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            continue;
        }
        let key = rest[key_start..i].trim().to_string();
        i += 1; // skip '='
        let val = if i < len && bytes[i] == b'"' {
            i += 1;
            let val_start = i;
            while i < len && bytes[i] != b'"' {
                i += 1;
            }
            let s = rest[val_start..i].to_string();
            if i < len && bytes[i] == b'"' {
                i += 1;
            }
            s
        } else {
            let val_start = i;
            while i < len && !bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            rest[val_start..i].to_string()
        };
        if !key.is_empty() {
            map.insert(key, val);
        }
    }
    map
}

fn parse_u32_auto(raw: Option<&String>) -> u32 {
    let Some(s) = raw else {
        return 0;
    };
    let trimmed = s.trim();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16).unwrap_or(0)
    } else {
        trimmed.parse::<u32>().unwrap_or(0)
    }
}

fn strip_any_prefix<'a>(line: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    prefixes.iter().find_map(|p| line.strip_prefix(p))
}

/// Parses a `@PICO_IDENT ...` (or legacy `@P7501_IDENT ...`) line inside a multi-line response.
#[must_use]
pub fn parse_ident_line(input: &str) -> Option<PicoIdentFrame> {
    let rest = input
        .lines()
        .map(str::trim)
        .find_map(|l| strip_any_prefix(l, &["@PICO_IDENT ", "@P7501_IDENT "]))?;
    let kv = parse_kv_tokens(rest);
    Some(PicoIdentFrame {
        vdd_mv: parse_u32_auto(kv.get("vdd_mv")),
        nsw5v: parse_u32_auto(kv.get("nsw5v")) != 0,
        elec: kv.get("elec").cloned().unwrap_or_default(),
        loader: kv.get("loader").cloned().unwrap_or_default(),
        jedec: parse_u32_auto(kv.get("jedec")),
        flash: kv.get("flash").cloned().unwrap_or_default(),
        ipl_crc32: parse_u32_auto(kv.get("ipl_crc32")),
        hw: kv.get("hw").cloned().unwrap_or_default(),
        tv: kv.get("tv").cloned().unwrap_or_default(),
        state: kv.get("state").cloned().unwrap_or_default(),
        model: kv
            .get("model")
            .cloned()
            .unwrap_or_else(|| crate::constants::DEFAULT_MODEL_ID.to_string()),
        tier: kv.get("tier").cloned().unwrap_or_default(),
        caps: parse_u32_auto(kv.get("caps")),
        ssot: kv.get("ssot").cloned().unwrap_or_default(),
    })
}

/// Parses a `@PROG step=<cur>/<total> msg=<token>` line.
#[must_use]
pub fn parse_prog_line(line: &str) -> Option<PicoProgressEvent> {
    let rest = line.trim().strip_prefix("@PROG ")?;
    let kv = parse_kv_tokens(rest);
    let step_raw = kv.get("step")?;
    let (cur_str, total_str) = step_raw.split_once('/')?;
    let step = cur_str.parse::<u32>().ok()?;
    let total = total_str.parse::<u32>().ok()?;
    Some(PicoProgressEvent {
        step,
        total,
        msg: kv.get("msg").cloned().unwrap_or_default(),
    })
}

/// Parses an `@EVT kind=<KIND> ...` line.
#[must_use]
pub fn parse_evt_line(line: &str) -> Option<PicoEventFrame> {
    let rest = line.trim().strip_prefix("@EVT ")?;
    let mut fields = parse_kv_tokens(rest);
    let kind = fields.remove("kind")?;
    Some(PicoEventFrame { kind, fields })
}

/// Parses a `@PICO_RES cmd=<NAME> status=<OK|ERR> code=<...> elapsed_us=<u64>` (or legacy `@P7501_RES`) line.
#[must_use]
pub fn parse_res_line(input: &str) -> Option<PicoResultFrame> {
    let rest = input
        .lines()
        .rev()
        .map(str::trim)
        .find_map(|l| strip_any_prefix(l, &["@PICO_RES ", "@P7501_RES "]))?;
    let mut fields = parse_kv_tokens(rest);
    let cmd = fields.remove("cmd")?;
    let status = fields.remove("status").unwrap_or_else(|| "OK".to_string());
    let code = fields.remove("code").unwrap_or_else(|| "0".to_string());
    let elapsed_us = fields
        .remove("elapsed_us")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    Some(PicoResultFrame {
        cmd,
        status,
        code,
        elapsed_us,
        fields,
    })
}

fn parse_csv_hex_ops(raw: Option<&String>) -> Vec<String> {
    let Some(s) = raw else {
        return Vec::new();
    };
    let trimmed = s.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("NONE") {
        return Vec::new();
    }
    trimmed
        .split(',')
        .map(str::trim)
        .filter(|tok| !tok.is_empty() && !tok.eq_ignore_ascii_case("NONE"))
        .map(|tok| tok.to_ascii_uppercase())
        .collect()
}

/// Parses a `@PICO_BOOT_CLASS ...` (or legacy `@P7501_BOOT_CLASS ...`) line (selecting the final matching summary).
#[must_use]
pub fn parse_boot_class_line(input: &str) -> Option<PicoBootClassFrame> {
    let rest = input
        .lines()
        .rev()
        .map(str::trim)
        .find_map(|l| strip_any_prefix(l, &["@PICO_BOOT_CLASS ", "@P7501_BOOT_CLASS "]))?;
    let kv = parse_kv_tokens(rest);
    let verdict = kv.get("verdict")?.clone();
    Some(PicoBootClassFrame {
        verdict,
        build: kv
            .get("build")
            .cloned()
            .unwrap_or_else(|| "UNKNOWN".to_string()),
        hdd_autoboot: parse_u32_auto(kv.get("hdd_autoboot")) != 0,
        avout_ok: parse_u32_auto(kv.get("avout_ok")) != 0,
        vmute0: parse_u32_auto(kv.get("vmute0")) != 0,
        ntsc: parse_u32_auto(kv.get("ntsc")) != 0,
        rsv_ok: parse_u32_auto(kv.get("rsv_ok")) != 0,
        hdd_fail: parse_u32_auto(kv.get("hdd_fail")),
        bgo_err: parse_u32_auto(kv.get("bgo_err")),
        fpc_err: parse_u32_auto(kv.get("fpc_err")),
        fpc_to: parse_u32_auto(kv.get("fpc_to")),
        iic_err: parse_u32_auto(kv.get("iic_err")),
        odd_err: parse_u32_auto(kv.get("odd_err")),
        op7f_cnt: parse_u32_auto(kv.get("op7f_cnt")),
        op7f: parse_csv_hex_ops(kv.get("op7f")),
    })
}

/// Parses a `@PICO_TBUS_AUDIT ...` (or legacy `@P7501_TBUS_AUDIT ...`) line (selecting the final matching summary).
#[must_use]
pub fn parse_tbus_audit_line(input: &str) -> Option<PicoTbusAuditFrame> {
    let rest = input
        .lines()
        .rev()
        .map(str::trim)
        .find_map(|l| strip_any_prefix(l, &["@PICO_TBUS_AUDIT ", "@P7501_TBUS_AUDIT "]))?;
    let kv = parse_kv_tokens(rest);
    if !kv.contains_key("frames") {
        return None;
    }
    Some(PicoTbusAuditFrame {
        frames: parse_u32_auto(kv.get("frames")),
        br_rejected: parse_u32_auto(kv.get("br_rejected")),
        nak7f: parse_u32_auto(kv.get("nak7f")),
        ops: parse_csv_hex_ops(kv.get("ops")),
    })
}

/// Parses a `@PICO_FRAME seq=<u32> ts_us=<u64> type=<TAG> len=<u16> crc32=<hex8> <payload>` envelope (or legacy `@P7501_FRAME`).
#[must_use]
pub fn parse_push_frame_line(line: &str) -> Option<PicoPushFrame> {
    let rest = strip_any_prefix(line.trim(), &["@PICO_FRAME ", "@P7501_FRAME "])?;
    let mut kv = parse_kv_tokens(rest);
    let seq = kv.remove("seq").and_then(|s| s.parse::<u32>().ok())?;
    let ts_us = kv.remove("ts_us").and_then(|s| s.parse::<u64>().ok())?;
    let frame_type = kv.remove("type")?;
    let len = kv.remove("len").and_then(|s| s.parse::<u32>().ok())?;
    let crc_str = kv.remove("crc32")?;
    let crc32 = u32::from_str_radix(
        crc_str.trim_start_matches("0x").trim_start_matches("0X"),
        16,
    )
    .ok()?;
    let payload = rest
        .split("crc32=")
        .nth(1)
        .and_then(|after_crc| after_crc.split_once(char::is_whitespace))
        .map(|(_, body)| body.trim().to_string())
        .unwrap_or_default();
    Some(PicoPushFrame {
        seq,
        ts_us,
        frame_type,
        len,
        crc32,
        payload,
        fields: kv,
    })
}

/// Parses `@PICO_*` (and legacy `@P7501_*`) KV telemetry envelopes (`HOTPLUG`, `LIVE_MAP`, `DIAG_DEEP`, `GPS_ENV`, `ROUTE`, `XRAY`, `SURG`).
#[must_use]
pub fn parse_tagged_kv_line(line: &str) -> Option<PicoTaggedKvFrame> {
    let trimmed = line.trim();
    for (p1, p2, tag) in [
        ("@PICO_HOTPLUG ", "@P7501_HOTPLUG ", "HOTPLUG"),
        ("@PICO_LIVE_MAP ", "@P7501_LIVE_MAP ", "LIVE_MAP"),
        ("@PICO_DIAG_DEEP ", "@P7501_DIAG_DEEP ", "DIAG_DEEP"),
        ("@PICO_GPS_ENV ", "@P7501_GPS_ENV ", "GPS_ENV"),
        ("@PICO_ROUTE ", "@P7501_ROUTE ", "ROUTE"),
        ("@PICO_XRAY ", "@P7501_XRAY ", "XRAY"),
        ("@PICO_SURG ", "@P7501_SURG ", "SURG"),
    ] {
        if let Some(rest) = strip_any_prefix(trimmed, &[p1, p2]) {
            return Some(PicoTaggedKvFrame {
                tag: tag.to_string(),
                fields: parse_kv_tokens(rest),
            });
        }
    }
    None
}

/// Classifies any single structured `@PICO_*` / `@P7501_*` / `@PROG` / `@EVT` wire line.
#[must_use]
pub fn parse_wire_line(line: &str) -> Option<PicoWireMessage> {
    let trimmed = line.trim();
    if let Some(ident) = parse_ident_line(trimmed) {
        Some(PicoWireMessage::Ident(ident))
    } else if trimmed.starts_with("@PROG ") {
        parse_prog_line(trimmed).map(PicoWireMessage::Progress)
    } else if trimmed.starts_with("@EVT ") {
        parse_evt_line(trimmed).map(PicoWireMessage::Event)
    } else if let Some(bc) = parse_boot_class_line(trimmed) {
        Some(PicoWireMessage::BootClass(bc))
    } else if let Some(ta) = parse_tbus_audit_line(trimmed) {
        Some(PicoWireMessage::TbusAudit(ta))
    } else if let Some(pf) = parse_push_frame_line(trimmed) {
        Some(PicoWireMessage::PushFrame(pf))
    } else if let Some(kv) = parse_tagged_kv_line(trimmed) {
        Some(PicoWireMessage::TaggedKv(kv))
    } else {
        parse_res_line(trimmed).map(PicoWireMessage::Result)
    }
}
