/**
 * @file am34_mmio.h
 * @brief Matsushita AM34 / MN2DS0009 MMIO Aperture & Silicon Safety Interlocks for DigaOS.
 *
 * HARDWARE-INTEROPERABILITY PROTOTYPE -- NOT LEGALLY CLEAN-ROOM.
 *
 * Enforces runtime + compile-time barriers sourced from Rust SSOT (`generated/digaos_ssot.h`):
 *  - Lethal MMIO register (`0xC000100C..0xC000100F`)
 *  - SYSCON lockup aperture (`0xDC0F0000..0xDC0F000F`, 0x10 bytes preserving DAVIS stub at 0xDC0F0080)
 *  - Permanently Read-Only Layer-1 IPL Flash (`SA0..SA10`, `256 KiB` cached & uncached)
 *
 * @standard ISO/IEC 9899:2011 (C11)
 */

#ifndef PANADIGA_DIGAOS_AM34_MMIO_H
#define PANADIGA_DIGAOS_AM34_MMIO_H

#include "generated/digaos_ssot.h"

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Forbidden & Protected Regions (SSOT) */
#define AM34_DIGAOS_LETHAL_MMIO_START       DIGAOS_SSOT_LETHAL_MMIO_START
#define AM34_DIGAOS_LETHAL_MMIO_END         DIGAOS_SSOT_LETHAL_MMIO_END
#define AM34_DIGAOS_SYSCON_DANGER_START     DIGAOS_SSOT_SYSCON_DANGER_START
#define AM34_DIGAOS_SYSCON_DANGER_END       DIGAOS_SSOT_SYSCON_DANGER_END
#define AM34_DIGAOS_IPL_CS0_BASE            DIGAOS_SSOT_IPL_CS0_BASE
#define AM34_DIGAOS_IPL_CS0_END             DIGAOS_SSOT_IPL_CS0_END
#define AM34_DIGAOS_IPL_CS1_BASE            DIGAOS_SSOT_IPL_CS1_BASE
#define AM34_DIGAOS_IPL_CS1_END             DIGAOS_SSOT_IPL_CS1_END

/* SDRAM Boot Slots */
#define AM34_DIGAOS_PROG_RAM_BASE           DIGAOS_SSOT_PROG_RAM_BASE
#define AM34_DIGAOS_MAIN_RAM_BASE           DIGAOS_SSOT_MAIN_RAM_BASE

/* Verified AM34 Peripheral Apertures (SSOT) */
#define AM34_DIGAOS_SC0_CTR                 DIGAOS_SSOT_SC0_CTR
#define AM34_DIGAOS_SC0_TXB                 DIGAOS_SSOT_SC0_TXB
#define AM34_DIGAOS_SC0_RXB                 DIGAOS_SSOT_SC0_RXB
#define AM34_DIGAOS_SC0_STR                 DIGAOS_SSOT_SC0_STR
#define AM34_DIGAOS_SC0_TX_BUSY_MASK        DIGAOS_SSOT_SC0_TX_BUSY_MASK
#define AM34_DIGAOS_SC0_RX_READY_MASK       DIGAOS_SSOT_SC0_RX_READY_MASK
#define AM34_DIGAOS_SC0_SPIN_LIMIT          DIGAOS_SSOT_SC0_SPIN_LIMIT

#define AM34_DIGAOS_TBUS_BASE               DIGAOS_SSOT_TBUS_BASE
#define AM34_DIGAOS_TBUS_MBOX               DIGAOS_SSOT_TBUS_MBOX

#define AM34_DIGAOS_AIOF_BASE               DIGAOS_SSOT_AIOF_BASE
#define AM34_DIGAOS_AIOF_VMODESEL_OFF       DIGAOS_SSOT_AIOF_VMODESEL_OFF
#define AM34_DIGAOS_AIOF_FS0_OFF            DIGAOS_SSOT_AIOF_FS0_OFF
#define AM34_DIGAOS_AIOF_FS0_STD            DIGAOS_SSOT_AIOF_FS0_STD
#define AM34_DIGAOS_AIOF_FS0_NONSTD         DIGAOS_SSOT_AIOF_FS0_NONSTD
#define AM34_DIGAOS_AIOF_YC3_OFF            DIGAOS_SSOT_AIOF_YC3_OFF
#define AM34_DIGAOS_AIOF_YC3_MVAGC_TBC      DIGAOS_SSOT_AIOF_YC3_MVAGC
#define AM34_DIGAOS_AIOF_V_OFF              DIGAOS_SSOT_AIOF_V_OFF
#define AM34_DIGAOS_AIOF_V_ENABLE           DIGAOS_SSOT_AIOF_V_ENABLE
#define AM34_DIGAOS_AIOF_CONT_OFF           DIGAOS_SSOT_AIOF_CONT_OFF
#define AM34_DIGAOS_AIOF_CONT_0IRE          DIGAOS_SSOT_AIOF_CONT_0IRE
#define AM34_DIGAOS_AIOF_CONT_75IRE         DIGAOS_SSOT_AIOF_CONT_75IRE
#define AM34_DIGAOS_VMODESEL_NTSC           DIGAOS_SSOT_VMODESEL_NTSC
#define AM34_DIGAOS_VMODESEL_PAL_M          DIGAOS_SSOT_VMODESEL_PAL_M
#define AM34_DIGAOS_VMODESEL_PAL            DIGAOS_SSOT_VMODESEL_PAL

#define AM34_DIGAOS_AVDD_BASE               DIGAOS_SSOT_AVDD_BASE
#define AM34_DIGAOS_AVDD_DACOUT1_OFF        DIGAOS_SSOT_AVDD_DACOUT1_OFF
#define AM34_DIGAOS_AVDD_DACOUT1_MUTE_BIT   DIGAOS_SSOT_AVDD_DACOUT1_MUTE_BIT
#define AM34_DIGAOS_AVDD_DACOUT1_MUTE       DIGAOS_SSOT_AVDD_DACOUT1_MUTED
#define AM34_DIGAOS_AVDD_DACOUT1_ENABLE     DIGAOS_SSOT_AVDD_DACOUT1_UNMUTED
#define AM34_DIGAOS_AVDD_VOUTMODE0_OFF      DIGAOS_SSOT_AVDD_VOUTMODE0_OFF
#define AM34_DIGAOS_AVDD_VOUTMODE0_MUTE     0x0000U
#define AM34_DIGAOS_AVDD_VOUTMODE0_NORMAL   0x0001U
#define AM34_DIGAOS_AVDD_VOUTMODE0_COLORBAR 0x0011U
#define AM34_DIGAOS_AVDD_REC656IN_OFF       DIGAOS_SSOT_AVDD_REC656IN_OFF
#define AM34_DIGAOS_AVDD_NPALCTL0_OFF       DIGAOS_SSOT_AVDD_NPALCTL0_OFF
#define AM34_DIGAOS_AVDD_NPALCTL0_HI_KEEP   DIGAOS_SSOT_AVDD_NPALCTL0_HI_KEEP
#define AM34_DIGAOS_AVDD_CLK_OFF            DIGAOS_SSOT_AVDD_CLK_OFF
#define AM34_DIGAOS_AVDD_CLK_480I           DIGAOS_SSOT_AVDD_CLK_480I
#define AM34_DIGAOS_AVDD_ACTIVE_SIZE_480I   DIGAOS_SSOT_AVDD_ACTIVE_SIZE_480I
#define AM34_DIGAOS_AVDD_SYNC_480I          DIGAOS_SSOT_AVDD_SYNC_480I
#define AM34_DIGAOS_AVDD_CLK_576I           DIGAOS_SSOT_AVDD_CLK_576I
#define AM34_DIGAOS_AVDD_ACTIVE_SIZE_576I   DIGAOS_SSOT_AVDD_ACTIVE_SIZE_576I
#define AM34_DIGAOS_AVDD_SYNC_576I          DIGAOS_SSOT_AVDD_SYNC_576I
#define AM34_DIGAOS_AVDD_VDECCTL1_OFF       DIGAOS_SSOT_AVDD_VDECCTL1_OFF

#define AM34_DIGAOS_IIC0_BASE               DIGAOS_SSOT_IIC0_BASE
#define AM34_DIGAOS_IIC1_BASE               DIGAOS_SSOT_IIC1_BASE
#define AM34_DIGAOS_IIC_CTRL_OFF            0x0000UL
#define AM34_DIGAOS_IIC_TX_OFF              0x0004UL
#define AM34_DIGAOS_IIC_STAT_OFF            0x0008UL
#define AM34_DIGAOS_IIC_STAT_NACK_BIT       0x00000001UL
#define AM34_DIGAOS_IC3001_BR_BH7629_ADDR8_L 0x90U
#define AM34_DIGAOS_IC3001_BR_BH7629_ADDR8_H 0x92U
#define AM34_DIGAOS_IC3001_EC_C1AB2379_ADDR8 DIGAOS_SSOT_IC3001_EC_ADDR8
#define AM34_DIGAOS_TBUS_START_POFF_CMD      0x81U
#define AM34_DIGAOS_TBUS_POFF_BYE_CMD        0x83U

#define AM34_DIGAOS_SDCD_BASE               DIGAOS_SSOT_SDCD_BASE
#define AM34_DIGAOS_SDCD_BUS_CFG            DIGAOS_SSOT_SDCD_BUS_CFG
#define AM34_DIGAOS_SDCD_1BIT_MASK          0x00008000UL

#define AM34_DIGAOS_SECTOR_BYTES            DIGAOS_SSOT_SECTOR_BYTES
#define AM34_DIGAOS_MEIHFS_MBR_LBA          DIGAOS_SSOT_MEIHFS_MBR_LBA
#define AM34_DIGAOS_MEIHFS_JOURNAL_LBA      DIGAOS_SSOT_MEIHFS_JOURNAL_LBA
#define AM34_DIGAOS_MEIHFS_MBR_MIRROR_LBA   DIGAOS_SSOT_MEIHFS_MBR_MIRROR_LBA
#define AM34_DIGAOS_MEIHFS_PRIMARY_FW_LBA   DIGAOS_SSOT_MEIHFS_PRIMARY_FW_LBA
#define AM34_DIGAOS_MEIHFS_MIRROR_DELTA_LBA DIGAOS_SSOT_MEIHFS_MIRROR_DELTA_LBA
#define AM34_DIGAOS_MEIHFS_MIN_DISK_LBA     DIGAOS_SSOT_MEIHFS_MIN_DISK_LBA
#define AM34_DIGAOS_MEIHFS_MAX_BLOCKS_2KB   DIGAOS_SSOT_MEIHFS_MAX_BLOCKS_2KB

#define AM34_DIGAOS_CONFIG1_ID0117_PAGE     9U
#define AM34_DIGAOS_CONFIG1_ID0117_OFF      0x00F0U
#define AM34_DIGAOS_ID0117_NTSC             0x00U
#define AM34_DIGAOS_ID0117_PAL              0x01U
#define AM34_DIGAOS_MAIN3410_CFG_ID0117_PAL  0x00U
#define AM34_DIGAOS_MAIN3410_CFG_ID0117_NTSC 0x01U
#define AM34_DIGAOS_WAKEUP_XRESET_INVALID   DIGAOS_SSOT_WAKEUP_XRESET_INVALID

#define AM34_DIGAOS_DAVIS_CH0_BASE          DIGAOS_SSOT_DAVIS_CH0_BASE
#define AM34_DIGAOS_DAVIS_CH0_RST           DIGAOS_SSOT_DAVIS_CH0_RST
#define AM34_DIGAOS_DAVIS_CH1_BASE          DIGAOS_SSOT_DAVIS_CH1_BASE
#define AM34_DIGAOS_DAVIS_CH1_RST           DIGAOS_SSOT_DAVIS_CH1_RST
#define DIGAOS_SATA_BRIDGE_WAIT_MS          DIGAOS_SSOT_SATA_BRIDGE_WAIT_MS
#define DIGAOS_SATA_BRIDGE_WAIT_FAST_MS     DIGAOS_SSOT_SATA_BRIDGE_WAIT_FAST_MS
#define DIGAOS_SATA_BRIDGE_WAIT_SAFE_MS     DIGAOS_SSOT_SATA_BRIDGE_WAIT_SAFE_MS
#define DIGAOS_SATA_BRIDGE_WAIT_COMPAT_MS   DIGAOS_SSOT_SATA_BRIDGE_WAIT_COMPAT_MS

#define AM34_DIGAOS_AVDD_INTMASK0_OFF       DIGAOS_SSOT_AVDD_INTMASK0_OFF
#define AM34_DIGAOS_AVDD_INTMASK1_OFF       DIGAOS_SSOT_AVDD_INTMASK1_OFF
#define AM34_DIGAOS_AVDD_REAL_DACOUT1_OFF   DIGAOS_SSOT_AVDD_REAL_DACOUT1_OFF
#define AM34_DIGAOS_AVDD_REAL_DACOUT2_OFF   DIGAOS_SSOT_AVDD_REAL_DACOUT2_OFF
#define AM34_DIGAOS_AVDD_REAL_DACOUT3_OFF   DIGAOS_SSOT_AVDD_REAL_DACOUT3_OFF
#define AM34_DIGAOS_AVDD_REAL_DACOUT4_OFF   DIGAOS_SSOT_AVDD_REAL_DACOUT4_OFF
#define AM34_DIGAOS_AVDD_REAL_DACOUT5_OFF   DIGAOS_SSOT_AVDD_REAL_DACOUT5_OFF
#define AM34_DIGAOS_AVDD_REAL_VOUTMODE0_OFF DIGAOS_SSOT_AVDD_REAL_VOUTMODE0_OFF
#define AM34_DIGAOS_AVDD_REAL_VOUTMODE2_OFF DIGAOS_SSOT_AVDD_REAL_VOUTMODE2_OFF
#define AM34_DIGAOS_AVDD_REAL_VOUTMODE5_OFF DIGAOS_SSOT_AVDD_REAL_VOUTMODE5_OFF
#define AM34_DIGAOS_AVDD_REAL_BURSTLEV_OFF  DIGAOS_SSOT_AVDD_REAL_BURSTLEV_OFF

_Static_assert(AM34_DIGAOS_LETHAL_MMIO_START == 0xC000100CUL, "0xC000100C lethal lock guard required");
_Static_assert((AM34_DIGAOS_IPL_CS1_END - AM34_DIGAOS_IPL_CS1_BASE) == 0x00040000UL,
               "IPL Layer-1 guard must span full 256 KiB");
_Static_assert(AM34_DIGAOS_AIOF_VMODESEL_OFF == 0x0000UL, "AIOF_VMODESEL offset must match SSOT +0x00");
_Static_assert(AM34_DIGAOS_AVDD_DACOUT1_OFF == 0x0558UL, "AVDD_DACOUT1 offset must match SSOT +0x0558");
_Static_assert(AM34_DIGAOS_AVDD_VOUTMODE0_OFF == 0x0598UL, "AVDD_VOUTMODE0 offset must match SSOT +0x0598");
_Static_assert((AM34_DIGAOS_AVDD_DACOUT1_OFF != AM34_DIGAOS_AVDD_INTMASK0_OFF) &&
                   (AM34_DIGAOS_AVDD_DACOUT1_OFF != AM34_DIGAOS_AVDD_INTMASK1_OFF),
               "AVDD_DACOUT1 must be strictly disjoint from INTMASK0/INTMASK1");
_Static_assert((AM34_DIGAOS_AVDD_VOUTMODE0_OFF != AM34_DIGAOS_AVDD_INTMASK0_OFF) &&
                   (AM34_DIGAOS_AVDD_VOUTMODE0_OFF != AM34_DIGAOS_AVDD_INTMASK1_OFF),
               "AVDD_VOUTMODE0 must be strictly disjoint from INTMASK0/INTMASK1");
_Static_assert(DIGAOS_SSOT_AVDD_CLK_READ_ONLY == 1U,
               "AVDD +0x0402 is INTMASK0 in MV3BASE table and must be write-protected");
_Static_assert((AM34_DIGAOS_AVDD_NPALCTL0_OFF != AM34_DIGAOS_AVDD_INTMASK0_OFF) &&
                   (AM34_DIGAOS_AVDD_NPALCTL0_OFF != AM34_DIGAOS_AVDD_INTMASK1_OFF),
               "AVDD_NPALCTL0 must be strictly disjoint from INTMASK0/INTMASK1");
_Static_assert((AM34_DIGAOS_AVDD_REC656IN_OFF != AM34_DIGAOS_AVDD_INTMASK0_OFF) &&
                   (AM34_DIGAOS_AVDD_REC656IN_OFF != AM34_DIGAOS_AVDD_INTMASK1_OFF),
               "AVDD_REC656IN must be strictly disjoint from INTMASK0/INTMASK1");
_Static_assert(AM34_DIGAOS_AVDD_REAL_DACOUT1_OFF == 0x0558UL, "AVDD_REAL_DACOUT1 offset must match verified MV3BASE +0x0558");
_Static_assert(AM34_DIGAOS_AVDD_REAL_VOUTMODE0_OFF == 0x0598UL, "AVDD_REAL_VOUTMODE0 offset must match verified MV3BASE +0x0598");
_Static_assert(AM34_DIGAOS_AVDD_DACOUT1_ENABLE == 0x0DDFU, "AVDD_DACOUT1 unmuted value must match silicon 0x0DDF (bit15=0, low byte 0xDF = 6 video DACs powered)");
_Static_assert(AM34_DIGAOS_AVDD_DACOUT1_MUTE == 0x8D00U, "AVDD_DACOUT1 muted value must match silicon 0x8D00");

typedef enum digaos_tv_system {
    DIGAOS_TV_NTSC = 0,
    DIGAOS_TV_PAL_M = 1,
    DIGAOS_TV_PAL = 2,
    DIGAOS_TV_SECAM = 3
} digaos_tv_system_t;

typedef enum digaos_board_video_ic {
    DIGAOS_VIDEO_IC_BH7629KS2_BR_NA = 0,
    DIGAOS_VIDEO_IC_C1AB2379_EC = 1,
    DIGAOS_VIDEO_IC_BH7629KS2_GPIO_M6930LB = 2
} digaos_board_video_ic_t;

static inline bool am34_mmio_span_wraps_u32(uint32_t addr, uint32_t width) {
    return (width == 0UL) || (((uint64_t)addr + (uint64_t)width) > 0x100000000ULL);
}

static inline bool am34_mmio_span_overlaps(
    uint32_t addr,
    uint32_t width,
    uint32_t start,
    uint32_t end_excl
) {
    if ((width == 0UL) || (end_excl <= start)) {
        return false;
    }
    const uint64_t a_lo = (uint64_t)addr;
    const uint64_t a_hi = a_lo + (uint64_t)width;
    const uint64_t r_lo = (uint64_t)start;
    const uint64_t r_hi = (uint64_t)end_excl;
    return (a_lo < r_hi) && (r_lo < a_hi);
}

#define AM34_DIGAOS_CS0_NOR_START           0x80000000UL
#define AM34_DIGAOS_CS0_NOR_END             0x88000000UL

static inline bool am34_mmio_span_is_ipl(uint32_t addr, uint32_t width) {
    return am34_mmio_span_overlaps(addr, width, AM34_DIGAOS_IPL_CS0_BASE, AM34_DIGAOS_IPL_CS0_END) ||
           am34_mmio_span_overlaps(addr, width, AM34_DIGAOS_IPL_CS1_BASE, AM34_DIGAOS_IPL_CS1_END);
}

static inline bool am34_mmio_span_is_nor_ro(uint32_t addr, uint32_t width) {
    return am34_mmio_span_overlaps(addr, width, AM34_DIGAOS_CS0_NOR_START, AM34_DIGAOS_CS0_NOR_END);
}

static inline bool am34_mmio_is_ipl_addr(uint32_t addr) {
    return am34_mmio_span_is_ipl(addr, 1UL);
}

/**
 * Returns `true` when `[addr, addr + width)` overlaps lethal MMIO (`0xC000100C..100F`),
 * SYSCON (`0xDC0F0000..000F`), or wraps across the 32-bit physical boundary.
 * Writes across the entire CS0 NOR aperture (`0x80000000..0x87FFFFFF`) are additionally blocked via `am34_mmio_write_span_allowed`.
 */
static inline bool am34_mmio_span_is_forbidden(uint32_t addr, uint32_t width) {
    if (am34_mmio_span_wraps_u32(addr, width)) {
        return true;
    }
    if (am34_mmio_span_overlaps(
            addr, width, AM34_DIGAOS_LETHAL_MMIO_START, AM34_DIGAOS_LETHAL_MMIO_END)) {
        return true;
    }
    if (am34_mmio_span_overlaps(
            addr, width, AM34_DIGAOS_SYSCON_DANGER_START, AM34_DIGAOS_SYSCON_DANGER_END)) {
        return true;
    }
    return false;
}

static inline bool am34_mmio_is_forbidden(uint32_t addr) {
    return am34_mmio_span_is_forbidden(addr, 1UL);
}

static inline bool am34_mmio_span_is_avdd_intmask_ro(uint32_t addr, uint32_t width) {
    if (width == 0U) {
        return false;
    }
    const uint32_t lo = AM34_DIGAOS_AVDD_BASE + AM34_DIGAOS_AVDD_INTMASK0_OFF;
    const uint32_t hi_excl = AM34_DIGAOS_AVDD_BASE + AM34_DIGAOS_AVDD_INTMASK1_OFF + 2UL;
    const uint64_t end_excl = (uint64_t)addr + (uint64_t)width;
    return (end_excl > (uint64_t)lo) && ((uint64_t)addr < (uint64_t)hi_excl);
}

static inline bool am34_mmio_write_span_allowed(uint32_t addr, uint32_t width) {
    return !am34_mmio_span_is_forbidden(addr, width) &&
           !am34_mmio_span_is_nor_ro(addr, width) &&
           !am34_mmio_span_is_avdd_intmask_ro(addr, width);
}

static inline bool am34_mmio_write_allowed(uint32_t addr) {
    return am34_mmio_write_span_allowed(addr, 1UL);
}

#if defined(PANADIGA_DIGAOS_HOST_TEST) && (PANADIGA_DIGAOS_HOST_TEST != 0)
uint32_t digaos_host_mmio_read32(uint32_t addr);
uint16_t digaos_host_mmio_read16(uint32_t addr);
uint8_t digaos_host_mmio_read8(uint32_t addr);
void digaos_host_mmio_write32(uint32_t addr, uint32_t val);
void digaos_host_mmio_write16(uint32_t addr, uint16_t val);
void digaos_host_mmio_write8(uint32_t addr, uint8_t val);
void digaos_host_sleep_ms(uint32_t ms);
#else
static inline uint32_t digaos_host_mmio_read32(uint32_t addr) {
    return *(volatile const uint32_t *)(uintptr_t)addr;
}
static inline uint16_t digaos_host_mmio_read16(uint32_t addr) {
    return *(volatile const uint16_t *)(uintptr_t)addr;
}
static inline uint8_t digaos_host_mmio_read8(uint32_t addr) {
    return *(volatile const uint8_t *)(uintptr_t)addr;
}
static inline void digaos_host_mmio_write32(uint32_t addr, uint32_t val) {
    *(volatile uint32_t *)(uintptr_t)addr = val;
}
static inline void digaos_host_mmio_write16(uint32_t addr, uint16_t val) {
    *(volatile uint16_t *)(uintptr_t)addr = val;
}
static inline void digaos_host_mmio_write8(uint32_t addr, uint8_t val) {
    *(volatile uint8_t *)(uintptr_t)addr = val;
}
static inline void digaos_host_sleep_ms(uint32_t ms) {
    /* Calibrated AM34 bare-metal busy-wait delay (zero heap, zero float, bounded loop). */
    for (uint32_t i = 0u; i < ms; ++i) {
        for (volatile uint32_t spin = 0u; spin < 4096u; ++spin) {
        }
    }
}
#endif

static inline bool am34_mmio_read32(uint32_t addr, uint32_t *out_val) {
    if ((out_val == NULL) || am34_mmio_span_is_forbidden(addr, 4UL)) {
        return false;
    }
    *out_val = digaos_host_mmio_read32(addr);
    return true;
}

static inline bool am34_mmio_read16(uint32_t addr, uint16_t *out_val) {
    if ((out_val == NULL) || am34_mmio_span_is_forbidden(addr, 2UL)) {
        return false;
    }
    *out_val = digaos_host_mmio_read16(addr);
    return true;
}

static inline bool am34_mmio_read8(uint32_t addr, uint8_t *out_val) {
    if ((out_val == NULL) || am34_mmio_span_is_forbidden(addr, 1UL)) {
        return false;
    }
    *out_val = digaos_host_mmio_read8(addr);
    return true;
}

static inline bool am34_mmio_write32(uint32_t addr, uint32_t val) {
    if (!am34_mmio_write_span_allowed(addr, 4UL)) {
        return false;
    }
    digaos_host_mmio_write32(addr, val);
    return true;
}

static inline bool am34_mmio_write16(uint32_t addr, uint16_t val) {
    if (!am34_mmio_write_span_allowed(addr, 2UL)) {
        return false;
    }
    digaos_host_mmio_write16(addr, val);
    return true;
}

static inline bool am34_mmio_write8(uint32_t addr, uint8_t val) {
    if (!am34_mmio_write_span_allowed(addr, 1UL)) {
        return false;
    }
    digaos_host_mmio_write8(addr, val);
    return true;
}

#ifdef __cplusplus
}
#endif

#endif /* PANADIGA_DIGAOS_AM34_MMIO_H */
