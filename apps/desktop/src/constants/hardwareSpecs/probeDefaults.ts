/**
 * @file constants/hardwareSpecs/probeDefaults.ts
 * @brief SSOT hardware defaults for SDRAM/MMIO probes, Matshita unlocks, NVRAM hex spans, and LVTTL limits.
 */

import { SSOT_AM34_BUS_CONSTANTS, SSOT_DEFAULT_MODEL_ID } from '@/models/generated/ssot';

export const DEFAULT_DIGA_MODEL_ID = SSOT_DEFAULT_MODEL_ID;

export const AM34_NVRAM_UNCACHED_BASE_HEX = SSOT_AM34_BUS_CONSTANTS.nvramUncachedBaseHex;
export const AM34_SDRAM_STUB_RAW_HEX = SSOT_AM34_BUS_CONSTANTS.sdramStubRawAddrHex;
export const AM34_SDRAM_DEMO_WRITE_CMD = `WW ${SSOT_AM34_BUS_CONSTANTS.sdramStubRawAddrHex} 0xDEADBEEF`;

export const AM34_RSP_CALLBACK_VA_HEX = '0x50401F3C';
export const AIOF_FS0_VA = 0x8800002c;
export const AIOF_FS0_VA_HEX = '0x8800002C';
export const AM34_SDRAM_VOLATILE_PROBE_HEX = '0x570DF34A';

export const SPANSION_NVRAM_START_HEX = '0x007F0000';
export const SPANSION_NVRAM_END_HEX = '0x007FFFFF';

export const MATSHITA_FE_UNLOCK_CMD = 'PASS 0x4d415453 0x48495441';

export const PICO_LVTTL_ABSOLUTE_MAX_VOLTS = 3.6;
