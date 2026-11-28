//! Wire frame types for PicoFW `@PICO_*` (and legacy `@P7501_*`) structured telemetry.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ssot::registry::{HardwareProfileRegistry, NorRegionKind, NorRegionPolicy};

/// Structured 4-stage target identification frame (`@P7501_IDENT ...`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PicoIdentFrame {
    pub vdd_mv: u32,
    pub nsw5v: bool,
    pub elec: String,
    pub loader: String,
    pub jedec: u32,
    pub flash: String,
    pub ipl_crc32: u32,
    pub hw: String,
    pub tv: String,
    pub state: String,
    pub model: String,
    pub tier: String,
    pub caps: u32,
    pub ssot: String,
}

impl PicoIdentFrame {
    /// Derives the cached/GDB RSP NVRAM base hex string (`0x807F0000`, `0x803F0000`, `0x801F0000`, `0x80FE0000`)
    /// from the relational v2 `HardwareProfileRegistry`, returning `None` (fail-closed) when no writable EEMUL exists.
    #[must_use]
    pub fn nvram_base_hex(&self) -> Option<String> {
        let model_trimmed = self.model.trim();
        if !model_trimmed.is_empty()
            && let Ok(resolved) = HardwareProfileRegistry::builtin().resolve_model(model_trimmed)
        {
            if !resolved.flash_chip.as_ref().is_some_and(|c| c.writable) {
                return None;
            }
            return resolved
                .nor_layout
                .as_ref()
                .and_then(|l| l.find_region(NorRegionKind::Eemul))
                .filter(|r| r.policy == NorRegionPolicy::NvramSanitize)
                .map(|ee| {
                    format!(
                        "0x{:08X}",
                        crate::constants::AM34_FLASH_BASE + ee.start_offset
                    )
                });
        }

        let f = self.flash.to_ascii_uppercase();
        if f.contains("MX29LV320B") || f.contains("MR27V802") {
            None
        } else if f.contains("S29GL128N") || f.contains("16MB") {
            Some("0x80FE0000".to_string())
        } else if f.contains("S29JL064H") || f.contains("8MB") {
            Some(crate::constants::AM34_NVRAM_BASE_HEX.to_string())
        } else if f.contains("S29AL032D")
            || f.contains("S29JL032H")
            || f.contains("MX29LV320T")
            || f.contains("4MB")
        {
            Some("0x803F0000".to_string())
        } else if f.contains("S29AL016D") || f.contains("2MB") {
            Some("0x801F0000".to_string())
        } else {
            None
        }
    }
}

/// Structured atomic job progress event (`@PROG step=<cur>/<total> msg=<token>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PicoProgressEvent {
    pub step: u32,
    pub total: u32,
    pub msg: String,
}

/// Structured asynchronous probe event (`@EVT kind=<KIND> ...`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PicoEventFrame {
    pub kind: String,
    pub fields: BTreeMap<String, String>,
}

/// Structured command epilogue frame (`@P7501_RES cmd=<NAME> status=<OK|ERR> code=<0|E05|...> elapsed_us=<u64>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PicoResultFrame {
    pub cmd: String,
    pub status: String,
    pub code: String,
    pub elapsed_us: u64,
    pub fields: BTreeMap<String, String>,
}

impl PicoResultFrame {
    /// Returns true when the command completed with `status=OK` and `code=0`.
    #[must_use]
    pub fn is_ok(&self) -> bool {
        self.status.eq_ignore_ascii_case("OK")
            && (self.code == "0" || self.code.eq_ignore_ascii_case("OK"))
    }
}

/// Real-time on-chip AM34 boot classification frame (`@P7501_BOOT_CLASS ...`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PicoBootClassFrame {
    pub verdict: String,
    pub build: String,
    #[serde(default)]
    pub hdd_autoboot: bool,
    pub avout_ok: bool,
    pub vmute0: bool,
    pub ntsc: bool,
    pub rsv_ok: bool,
    pub hdd_fail: u32,
    pub bgo_err: u32,
    pub fpc_err: u32,
    pub fpc_to: u32,
    pub iic_err: u32,
    pub odd_err: u32,
    pub op7f_cnt: u32,
    pub op7f: Vec<String>,
}

/// Real-time Timer-MCU T-BUS audit frame (`@P7501_TBUS_AUDIT ...`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PicoTbusAuditFrame {
    pub frames: u32,
    pub br_rejected: u32,
    pub nak7f: u32,
    pub ops: Vec<String>,
}

/// Generic SRAM-staged push envelope (`@P7501_FRAME seq=... ts_us=... type=... len=... crc32=... <payload>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PicoPushFrame {
    pub seq: u32,
    pub ts_us: u64,
    pub frame_type: String,
    pub len: u32,
    pub crc32: u32,
    pub payload: String,
    pub fields: BTreeMap<String, String>,
}

/// Generic thin KV telemetry envelope for `@P7501_HOTPLUG`, `@P7501_LIVE_MAP`, `@P7501_DIAG_DEEP`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PicoTaggedKvFrame {
    pub tag: String,
    pub fields: BTreeMap<String, String>,
}

/// Unified parsed wire frame from a `@PICO_*` / `@P7501_*` / `@PROG` / `@EVT` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PicoWireMessage {
    Ident(PicoIdentFrame),
    Progress(PicoProgressEvent),
    Event(PicoEventFrame),
    BootClass(PicoBootClassFrame),
    TbusAudit(PicoTbusAuditFrame),
    PushFrame(PicoPushFrame),
    TaggedKv(PicoTaggedKvFrame),
    Result(PicoResultFrame),
}
