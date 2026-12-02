/**
 * @file components/silicon/siliconFormatters.ts
 * @brief Pure hexadecimal formatting helpers for Silicon Explorer views.
 */

import { AIOF_FS0_VA } from '@/constants';

export const HEX_RADIX = 16;
export const HEX_U32_PAD = 8;
export const HEX_U16_PAD = 4;
export const HEX_BYTE_PAD = 2;
export const BYTE_MASK = 0xff;
export { AIOF_FS0_VA };

export function formatHexU32(val: number): string {
  return `0x${(val >>> 0).toString(HEX_RADIX).toUpperCase().padStart(HEX_U32_PAD, '0')}`;
}

export function formatHexU16(val: number): string {
  return val.toString(HEX_RADIX).toUpperCase().padStart(HEX_U16_PAD, '0');
}

export function formatHexByte(val: number): string {
  return (val & BYTE_MASK).toString(HEX_RADIX).toUpperCase().padStart(HEX_BYTE_PAD, '0');
}

export function formatHexBytes(bytes: readonly number[]): string {
  return bytes.map((b) => formatHexByte(b)).join(' ');
}
