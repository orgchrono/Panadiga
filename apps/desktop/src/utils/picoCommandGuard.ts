/**
 * @file utils/picoCommandGuard.ts
 * @brief Pure SSOT-backed interactive Pico command validator for USB CDC, Android USB-OTG, and BLE NUS.
 */

import {
  AM34_FLASH_BUS_BASE,
  AM34_FLASH_UNCACHED_BASE,
  AM34_LETHAL_MMIO_WINDOW_BYTES,
  AM34_LETHAL_SYSCON_ADDR,
  AM34_LETHAL_SYSCON_WINDOW_BYTES,
  HEX32_PAD_WIDTH,
  PICO_ASCII_PRINTABLE_MIN,
  PICO_ASCII_PRINTABLE_MAX,
  PICO_CLI_LINE_MAX_CHARS,
  PICO_CONSOLE_ALIAS_COMMANDS,
  SPANSION_IPL_END_OFFSET,
} from '@/constants';
import { PICO_COMMAND_IDS, SSOT_AM34_BUS_CONSTANTS } from '@/models/generated/ssot';

const BYTE_HEX_CHARS = 2;
const HEX_RADIX = 16;
const MIN_HEX_TOKEN_LEN = 8;
const SA_END_INDEX = 10;
const WRITE_PAYLOAD_TOKENS: readonly string[] = ['W ', 'E ', 'FAST_WRITE', 'FAST_ERASE', 'ERASE', 'WRITEMEM', 'MEM:', 'M'];
const UPPER_NOR_GATED_VERBS: readonly string[] = ['FAST_WRITE', 'FAST_ERASE'];
const WRITE_VERBS: readonly string[] = ['FAST_WRITE', 'FAST_ERASE', 'ERASE', 'WRITEMEM'];
const UART_TUNNEL_VERBS: readonly string[] = ['UARTSEND', 'UARTTXHEX', 'WAITTX', 'PANARSP'];

export type PicoCommandGuardReason =
  | 'empty'
  | 'ascii'
  | 'catalog'
  | 'lethal_mmio'
  | 'ipl_ro'
  | 'upper_nor_confirm';

export type PicoCommandGuardResult =
  | { readonly ok: true; readonly command: string }
  | { readonly ok: false; readonly reason: PicoCommandGuardReason; readonly head: string };

function isSingleLinePrintableAscii(text: string): boolean {
  return [...text].every((ch) => {
    const code = ch.charCodeAt(0);
    return code >= PICO_ASCII_PRINTABLE_MIN && code <= PICO_ASCII_PRINTABLE_MAX;
  });
}

function isKnownCommandHead(head: string): boolean {
  const catalog: readonly string[] = PICO_COMMAND_IDS;
  return catalog.includes(head) || PICO_CONSOLE_ALIAS_COMMANDS.includes(head);
}

function parseHexToken(raw: string): number | null {
  const clean = raw.replace(/_/g, '');
  const hasPrefix = clean.startsWith('0X');
  const hex = hasPrefix ? clean.slice(BYTE_HEX_CHARS) : clean;
  if (!hex || hex.length > HEX32_PAD_WIDTH || !/^[0-9A-F]+$/.test(hex)) {
    return null;
  }
  if (!hasPrefix && hex.length < MIN_HEX_TOKEN_LEN) {
    return null;
  }
  const parsed = Number.parseInt(hex, HEX_RADIX);
  return Number.isFinite(parsed) ? parsed >>> 0 : null;
}

function extractHexAddresses(upperText: string): readonly number[] {
  return upperText
    .split(/[^0-9A-Z_]+/)
    .map(parseHexToken)
    .filter((val): val is number => val !== null);
}

function decodeHexAsciiPayload(hexTok: string): string | null {
  const clean = hexTok.replace(/^0X/, '');
  if (!clean || clean.length % BYTE_HEX_CHARS !== 0 || !/^[0-9A-F]+$/.test(clean)) {
    return null;
  }
  const pairs = clean.match(/../g) ?? [];
  return pairs.map((pair) => String.fromCharCode(Number.parseInt(pair, HEX_RADIX))).join('').toUpperCase();
}

function extractTunnelDecodedText(head: string, upperText: string): string | null {
  const body = upperText.slice(head.length).trim();
  const inner = body.startsWith('LOW:') ? body.slice(AM34_LETHAL_MMIO_WINDOW_BYTES).trim() : body;
  if (head === 'UARTSEND' || head === 'PANARSP') {
    return inner;
  }
  if (head === 'UARTTXHEX') {
    const firstTok = inner.split(/\s+/)[0] ?? '';
    return decodeHexAsciiPayload(firstTok);
  }
  if (head === 'WAITTX') {
    const afterQuote = upperText.split('"')[2] ?? '';
    const firstTok = afterQuote.trim().split(/\s+/)[0] ?? '';
    return decodeHexAsciiPayload(firstTok);
  }
  return null;
}

function touchesLethalMmio(upperText: string): boolean {
  const compact = upperText.replace(/_/g, '');
  if (compact.includes('C000100C') || compact.includes('DC0F0000')) {
    return true;
  }
  const lethal0 = SSOT_AM34_BUS_CONSTANTS.lethalMmioRegAddr >>> 0;
  const lethal1 = AM34_LETHAL_SYSCON_ADDR >>> 0;
  return extractHexAddresses(upperText).some((addr) => {
    const inside0 = addr >= lethal0 && addr < lethal0 + AM34_LETHAL_MMIO_WINDOW_BYTES;
    const inside1 = addr >= lethal1 && addr < lethal1 + AM34_LETHAL_SYSCON_WINDOW_BYTES;
    return inside0 || inside1;
  });
}

function isCriticalIplToken(tok: string): boolean {
  if (/^SA([0-9]|10)$/.test(tok) && Number(tok.slice(BYTE_HEX_CHARS)) <= SA_END_INDEX) {
    return true;
  }
  const addr = parseHexToken(tok);
  if (addr === null) return false;
  const cachedIplEnd = (AM34_FLASH_BUS_BASE + SPANSION_IPL_END_OFFSET) >>> 0;
  const uncachedIplEnd = (AM34_FLASH_UNCACHED_BASE + SPANSION_IPL_END_OFFSET) >>> 0;
  return (
    (addr >= (AM34_FLASH_BUS_BASE >>> 0) && addr < cachedIplEnd) ||
    (addr >= (AM34_FLASH_UNCACHED_BASE >>> 0) && addr < uncachedIplEnd)
  );
}

function hasWriteIntent(upperText: string): boolean {
  return WRITE_PAYLOAD_TOKENS.some((tok) => upperText.includes(tok));
}

export function validateInteractivePicoCommandClient(rawCommand: string): PicoCommandGuardResult {
  const trimmed = rawCommand.trim();
  if (!trimmed) {
    return { ok: false, reason: 'empty', head: '' };
  }
  if (trimmed.length > PICO_CLI_LINE_MAX_CHARS || !isSingleLinePrintableAscii(trimmed)) {
    return { ok: false, reason: 'ascii', head: '' };
  }
  const upper = trimmed.toUpperCase();
  const tokens = upper.split(/\s+/);
  const head = tokens[0] ?? '';
  if (!isKnownCommandHead(head)) {
    return { ok: false, reason: 'catalog', head };
  }

  const decoded = UART_TUNNEL_VERBS.includes(head) ? extractTunnelDecodedText(head, upper) : null;
  if (touchesLethalMmio(upper) || (decoded !== null && touchesLethalMmio(decoded))) {
    return { ok: false, reason: 'lethal_mmio', head };
  }

  const isSectorPatch = head === 'SECTOR' && tokens[1] === 'PATCH';
  if ((UPPER_NOR_GATED_VERBS.includes(head) || isSectorPatch) && !tokens.includes('CONFIRM_UPPER_NOR')) {
    return { ok: false, reason: 'upper_nor_confirm', head };
  }
  if ((WRITE_VERBS.includes(head) || isSectorPatch) && tokens.slice(1).some(isCriticalIplToken)) {
    return { ok: false, reason: 'ipl_ro', head };
  }

  const tunnelTargets = [upper.slice(head.length).trim(), decoded].filter(
    (item): item is string => Boolean(item),
  );
  const tunnelHitsIpl = tunnelTargets.some(
    (body) =>
      hasWriteIntent(body) &&
      body.split(/[\s:,]+/).some(isCriticalIplToken),
  );
  if (tunnelHitsIpl) {
    return { ok: false, reason: 'ipl_ro', head };
  }

  return { ok: true, command: upper };
}
