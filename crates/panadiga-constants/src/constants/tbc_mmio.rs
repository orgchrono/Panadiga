#![deny(unsafe_code)]

//! Clean-room Matsushita AM34 / UniPhier Time-Base Corrector (`AIOF`, `AVDD`, `IIC0/1`, `IC7501`)
//! and System Control (`WDBC`, `SYS_STATUS`) memory-mapped register SSOT.

/// `AIOF` Video Output / TBC Control Register Block Base (`0x8800_0000`).
pub const AM34_AIOF_BASE: u32 = 0x8800_0000;
/// `AIOF` Video Mode Select register offset (`+0x00`).
pub const AIOF_VMODESEL_OFF: u32 = 0x00;
/// `AIOF_VMODESEL` value for `NTSC` (`0x8020`).
pub const AIOF_VMODESEL_NTSC: u16 = 0x8020;
/// `AIOF_VMODESEL` value for Brazilian `PAL-M` (`0x8021`).
pub const AIOF_VMODESEL_PAL_M: u16 = 0x8021;
/// `AIOF_VMODESEL` value for `PAL` (`0x8027`).
pub const AIOF_VMODESEL_PAL: u16 = 0x8027;
/// `AIOF` Y/C separation register 0 offset (`+0x10`).
pub const AIOF_YC0_OFF: u32 = 0x10;
/// `AIOF` Automatic Color Control register 0 offset (`+0x14`).
pub const AIOF_ACC0_OFF: u32 = 0x14;
/// `AIOF` TBC sync slice register 0 offset (`+0x1C`).
pub const AIOF_TBCSS0_OFF: u32 = 0x1C;
/// `AIOF` Time Base Corrector control register offset (`+0x24`).
pub const AIOF_TBC_OFF: u32 = 0x24;
/// `AIOF` Frame Synchronizer register 0 offset (`+0x2C`).
pub const AIOF_FS0_OFF: u32 = 0x2C;
/// `AIOF_FS0` standard signal frame-sync preset (`0x40F0`).
pub const AIOF_FS0_STANDARD: u16 = 0x40F0;
/// `AIOF_FS0` non-standard (LaserDisc/VHS pause/240p) frame-sync preset (`0xC0F0`).
pub const AIOF_FS0_NON_STANDARD: u16 = 0xC0F0;
/// `AIOF` Sync detector status register offset (`+0x30`).
pub const AIOF_SDET_OFF: u32 = 0x30;
/// `AIOF` Video mode detection readback register offset (`+0x38`).
pub const AIOF_VMODDET_OFF: u32 = 0x38;
/// `AIOF` Automatic Gain Control register 1 offset (`+0x46`).
pub const AIOF_AGC1_OFF: u32 = 0x46;
/// `AIOF` Video output selector register offset (`+0x5C`).
pub const AIOF_VOUTSEL_OFF: u32 = 0x5C;
/// `AIOF` Y/C separation & chroma register 3 offset (`+0x64`).
pub const AIOF_YC3_OFF: u32 = 0x64;
/// `AIOF_YC3` bit 5 enabling MVAGC Line TBC (`0x0020`).
pub const AIOF_YC3_MVAGC_LINE_TBC_BIT: u16 = 0x0020;
/// `AIOF` vertical / clock control register `V` offset (`+0x66`).
pub const AIOF_V_OFF: u32 = 0x66;
/// `AIOF_V` preset `[93]` `clock_start` value (`0x8001`).
pub const AIOF_V_CLOCK_START: u16 = 0x8001;
/// `AIOF_V` preset `[94]` `ddr_stop` value (`0x8039`).
pub const AIOF_V_DDR_STOP: u16 = 0x8039;
/// `AIOF` test/reset control register `TEST1` offset (`+0x6C`).
pub const AIOF_TEST1_OFF: u32 = 0x6C;
/// `AIOF_TEST1` default operating value from Preset `[0]` `common` (`0xB040`).
pub const AIOF_TEST1_DEFAULT: u16 = 0xB040;
/// `AIOF_TEST1` soft-reset active-low clear mask (`& 0x7FFF`, `AIOF_SoftReset`).
pub const AIOF_TEST1_SOFT_RESET_MASK: u16 = 0x7FFF;
/// `AIOF` Noise reduction register 0 offset (`+0x78`).
pub const AIOF_NR0_OFF: u32 = 0x78;
/// `AIOF` ACC readback telemetry register offset (`+0x80`).
pub const AIOF_RDACC_OFF: u32 = 0x80;
/// `AIOF` Macrovision/copy-guard detector readback register offset (`+0x82`).
pub const AIOF_RDMV_OFF: u32 = 0x82;
/// `AIOF` sync detector status readback register offset (`+0x84`).
pub const AIOF_RDDET_OFF: u32 = 0x84;
/// `AIOF` secondary detector status readback register offset (`+0x92`).
pub const AIOF_RDDET1_OFF: u32 = 0x92;
/// `AIOF` Frame counter telemetry register offset (`+0x94`).
pub const AIOF_RDFCNT_OFF: u32 = 0x94;
/// `AIOF` Contrast / luma control register offset (`+0xA4`).
pub const AIOF_CONT_OFF: u32 = 0xA4;
/// `AIOF` Emphasis control register offset (`+0xB4`).
pub const AIOF_EMPHA_OFF: u32 = 0xB4;
/// `AIOF_CONT` lighter black-level setup preset (`0 IRE` NTSC-J, `0x4000`).
pub const AIOF_CONT_SETUP_0IRE_LIGHTER: u16 = 0x4000;
/// `AIOF_CONT` darker black-level setup preset (`7.5 IRE` NTSC-M, `0x8000`).
pub const AIOF_CONT_SETUP_75IRE_DARKER: u16 = 0x8000;

/// `AVDD` Analog Video Decoder / DNR Register Block Base (`0x8980_0000`).
pub const AM34_AVDD_BASE: u32 = 0x8980_0000;
/// `AVDD` VBI control register offset (`+0x03B4`).
pub const AVDD_VBICTL_OFF: u32 = 0x03B4;
/// `AVDD` CGMS copy-generation register 0 offset (`+0x03C4`).
pub const AVDD_CGMS0_OFF: u32 = 0x03C4;
/// `AVDD` Analog copy-protection mode A offset (`+0x03CC`).
pub const AVDD_MVMODEA_OFF: u32 = 0x03CC;
/// `AVDD` Analog copy-protection mode B offset (`+0x03FC`).
pub const AVDD_MVMODEB_OFF: u32 = 0x03FC;
/// `AVDD` Interrupt Mask register 0 offset (`+0x0402`, verified in `AVDD` core — never DAC control).
pub const AVDD_INTMASK0_OFF: u32 = 0x0402;
/// `AVDD` Interrupt Mask register 1 offset (`+0x0404`, verified in `AVDD` core — never DAC control).
pub const AVDD_INTMASK1_OFF: u32 = 0x0404;
/// `AVDD` Video DAC output control 1 offset (`+0x0558`, verified `MV3BASE` + `DACOUT1`).
pub const AVDD_DACOUT1_OFF: u32 = 0x0558;
/// `AVDD` Video DAC output control 2 offset (`+0x055A`).
pub const AVDD_DACOUT2_OFF: u32 = 0x055A;
/// `AVDD` Video DAC output control 3 offset (`+0x055C`).
pub const AVDD_DACOUT3_OFF: u32 = 0x055C;
/// `AVDD` Video DAC output control 4 offset (`+0x055E`).
pub const AVDD_DACOUT4_OFF: u32 = 0x055E;
/// `AVDD` Video DAC output control 5 offset (`+0x0560`).
pub const AVDD_DACOUT5_OFF: u32 = 0x0560;
/// `AVDD_DACOUT1` active unmuted output preset (`0x0DDF`).
pub const AVDD_DACOUT1_UNMUTED: u16 = 0x0DDF;
/// `AVDD_DACOUT1` muted output preset (`0x8D00`).
pub const AVDD_DACOUT1_MUTED: u16 = 0x8D00;
/// `AVDD_DACOUT1` bit 15 mute flag (`0x8000`).
pub const AVDD_DACOUT1_MUTE_BIT: u16 = 0x8000;
/// `AVDD` Video output mode register 0 offset (`+0x0598`, verified `MV3BASE` + `VOUTMODE0`).
pub const AVDD_VOUTMODE0_OFF: u32 = 0x0598;
/// `AVDD` Video output mode register 2 offset (`+0x059C`).
pub const AVDD_VOUTMODE2_OFF: u32 = 0x059C;
/// `AVDD` Video output mode register 5 offset (`+0x05A2`).
pub const AVDD_VOUTMODE5_OFF: u32 = 0x05A2;
/// `AVDD` Color burst level register offset (`+0x05AA`).
pub const AVDD_BURSTLEV_OFF: u32 = 0x05AA;
/// `AVDD` BT.656 input configuration offset (`+0x050C`).
pub const AVDD_REC656IN_OFF: u32 = 0x050C;
/// `AVDD` NTSC/PAL encoder control 0 offset (`+0x0624`).
pub const AVDD_NPALCTL0_OFF: u32 = 0x0624;
/// Upper 16-bit control halfword observed live on DMR-EH55 (`0x89800624` high bits `0x0005_0000`).
pub const AVDD_NPALCTL0_PRESERVED_HI_WORD: u32 = 0x0005_0000;
/// `AVDD_CLK` timing/clock control offset (`+0x0402`).
pub const AVDD_CLK_OFF: u32 = 0x0402;
/// `AVDD_CLK` preset for 480i NTSC (`0x4FB3`).
pub const AVDD_CLK_480I: u16 = 0x4FB3;
/// `AVDD_ACTIVE_SIZE` preset for 480i NTSC (`0x01E0_02D0`).
pub const AVDD_ACTIVE_SIZE_480I: u32 = 0x01E0_02D0;
/// `AVDD_SYNC` preset for 480i NTSC (`0x2800_0242`).
pub const AVDD_SYNC_480I: u32 = 0x2800_0242;
/// `AVDD_CLK` preset for 576i PAL (`0x4BB1`).
pub const AVDD_CLK_576I: u16 = 0x4BB1;
/// `AVDD_ACTIVE_SIZE` preset for 576i PAL (`0x0240_02D0`).
pub const AVDD_ACTIVE_SIZE_576I: u32 = 0x0240_02D0;
/// `AVDD_SYNC` preset for 576i PAL (`0x2800_0642`).
pub const AVDD_SYNC_576I: u32 = 0x2800_0642;
/// `AVDD` 3DNR parameter bank start offset (`+0x0754`).
pub const AVDD_DNRPARAM00_OFF: u32 = 0x0754;
/// `AVDD` 3DNR parameter commit/valid register offset (`+0x077C`).
pub const AVDD_DNRPARAMVALID_OFF: u32 = 0x077C;
/// `AVDD` Video decoder control 1 offset (`+0x0858`).
pub const AVDD_VDECCTL1_OFF: u32 = 0x0858;
/// P7501 Pin 5 (`NSW5V`) upstream sense voltage in millivolts (`~5.15 V` via `IC1506` / `D7510`).
pub const P7501_NSW5V_UPSTREAM_MV: u32 = 5_150;
/// P7501 Pin 5 (`NSW5V`) measured idle standby voltage in millivolts (`~3.29 V`).
pub const P7501_NSW5V_MEASURED_MV: u32 = 3_290;

/// AM34 I2C Master Controller 0 MMIO Base (`0xD840_0000`).
pub const AM34_IIC0_BASE: u32 = 0xD840_0000;
/// AM34 I2C Master Controller 1 MMIO Base (`0xD840_1000`).
pub const AM34_IIC1_BASE: u32 = 0xD840_1000;
/// `IC3001` (`C1AB00002379` A/V Switch Matrix) 7-bit I2C slave address (`0x4A`, `src/iic33.c` `@ 0x570D627E`).
pub const IC3001_I2C_ADDR_7BIT: u8 = 0x4A;
/// `IC3001` (`C1AB00002379`) 8-bit I2C write address (`0x94`).
pub const IC3001_I2C_ADDR_8BIT_WRITE: u8 = 0x94;
/// `IC3001` (`C1AB00002379`) 8-bit I2C read address (`0x95`).
pub const IC3001_I2C_ADDR_8BIT_READ: u8 = 0x95;

/// `IC7501` Front-Panel / Timer TBUS Bridge MMIO Base (`0xDC01_0000`).
pub const AM34_IC7501_TBUS_BASE: u32 = 0xDC01_0000;
/// `IC7501` TBUS TX 16-byte mailbox base offset (`+0x10`, `0xDC01_0010`).
pub const AM34_IC7501_TBUS_TX_OFF: u32 = 0x10;
/// `IC7501` TBUS RX 16-byte mailbox base offset (`+0x20`, `0xDC01_0020`).
pub const AM34_IC7501_TBUS_RX_OFF: u32 = 0x20;
/// `IC7501` TBUS frame checksum byte offset (`+0x0F`, byte `[15]` of 16-byte packet).
pub const AM34_IC7501_TBUS_CHECKSUM_OFF: u32 = 0x0F;
/// `IC7501` TBUS RX/TX acknowledge strobe bit on `0xDC01_0000` (`bit 4 = 0x10`).
pub const IC7501_TBUS_ACK_STROBE_BIT: u8 = 0x10;
/// `IC7501` TBUS checksum bias subtracted from sum (`sum - 0x5B`).
pub const IC7501_TBUS_CHECKSUM_BIAS: u8 = 0x5B;
/// `IC7501` TBUS 255-second hung-up watchdog keepalive opcode (`0x8A`).
pub const IC7501_WDT_KEEPALIVE_CMD: u8 = 0x8A;
/// `IC7501` TBUS 7-character VFD text display opcode (`0xA3`, `FUN_4400599a`).
pub const IC7501_VFD_TEXT_CMD: u8 = 0xA3;
/// Precomputed checksum byte `[15]` for the 255-second keepalive frame (`(0x8A + 0x02 + 0xFF - 0x5B) & 0xFF = 0x30`).
pub const IC7501_WDT_255S_CHECKSUM: u8 = 0x30;

/// AM34 Watchdog / System Reset Control Register (`0xC000_1000`).
pub const AM34_WDBC_REG: u32 = 0xC000_1000;
/// AM34 System Status / F/E Reset Release Register (`0xC000_1008`, bit 15 `0x8000`).
pub const AM34_SYS_STATUS_REG: u32 = 0xC000_1008;
/// **FORBIDDEN LETHAL REGISTER (`0xC000_100C`)**: Reading this address halts the AM34 bus/WDT permanently.
pub const AM34_FORBIDDEN_LETHAL_REG: u32 = 0xC000_100C;
