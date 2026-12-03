/**
 * @file utils/picoCommandTokens.ts
 * @brief Pure SSOT-backed hex/span/tunnel/write-intent inspectors for P7501 Pico CLI payloads.
 */

import {
  AM34_FLASH_BUS_BASE,
  AM34_FLASH_UNCACHED_BASE,
  AM34_LETHAL_MMIO_WINDOW_BYTES,
  AM34_LETHAL_SYSCON_ADDR,
  AM34_LETHAL_SYSCON_WINDOW_BYTES,
  HEX32_PAD_WIDTH,
  SPANSION_FLASH_SIZE_BYTES,
  SPANSION_IPL_END_OFFSET,
} from '@/constants';
import { SSOT_AM34_BUS_CONSTANTS } from '@/models/generated/ssot';

const BYTE_HEX_CHARS = 2;
const HEX_RADIX = 16;
const DECIMAL_RADIX = 10;
const MIN_HEX_TOKEN_LEN = 8;
const SA_END_INDEX = 10;
const DEFAULT_ACCESS_SPAN_BYTES = 4;
const MAX_GUARD_SPAN_BYTES = 0x1000_0000;
const U32_ADDRESS_SPACE = 0x1_0000_0000;
const CS0_APERTURE_END = 0x8800_0000;
const LOW_PREFIX = 'LOW:';
const WRITE_PAYLOAD_WORDS: readonly string[] = Object.freeze([
  'WRITE',
  'WRITE32',
  'ERASE',
  'PATCH',
  'FORMAT',
  'JUMP',
  'PANAMON_TXN',
  'NORUNLOCK',
  'QRCMD',
  'FAST_WRITE',
  'FAST_ERASE',
  'WRITEMEM',
  'MEMW',
  'MW',
  'MB',
  'MH',
  'WB',
  'WH',
  'WW',
  'PW',
  'PB',
  'PH',
  'PO',
  'EB',
  'EW',
  'SW',
  'POKE',
  'WMEM',
  'JEDEC',
  'JEDEC_ERASE',
  'JEDEC_PROG',
  'BGO_BITCLEAR',
  'CALL',
  'PASSTHROUGH',
  'VFLASH',
  'PROG',
  'MEMSET',
  'BURN',
]);
const SINGLE_LETTER_WRITE_VERBS: readonly string[] = Object.freeze(['W', 'E', 'P']);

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

function parseSpanTokenBytes(raw: string | undefined): number {
  if (!raw) return DEFAULT_ACCESS_SPAN_BYTES;
  const noUs = raw.replace(/_/g, '');
  const clean = noUs.startsWith('0X') ? noUs.slice(BYTE_HEX_CHARS) : noUs;
  if (!clean) return DEFAULT_ACCESS_SPAN_BYTES;
  if (clean.length > HEX32_PAD_WIDTH) {
    return /^[0-9A-F]+$/.test(clean) ? MAX_GUARD_SPAN_BYTES : DEFAULT_ACCESS_SPAN_BYTES;
  }
  const dec = /^[0-9]+$/.test(clean) ? Number.parseInt(clean, DECIMAL_RADIX) : 0;
  const hex = /^[0-9A-F]+$/.test(clean) ? Number.parseInt(clean, HEX_RADIX) : 0;
  const best = Math.min(MAX_GUARD_SPAN_BYTES, Math.max(dec, hex));
  return best > 0 ? best : DEFAULT_ACCESS_SPAN_BYTES;
}

function spanOverlapsRange(addr: number, span: number, rangeStart: number, rangeLen: number): boolean {
  const start = addr >>> 0;
  const end = start + Math.max(DEFAULT_ACCESS_SPAN_BYTES, span);
  if (end > U32_ADDRESS_SPACE) return true;
  return start < rangeStart + rangeLen && end > rangeStart;
}

function decodeStrictHexAsciiPayload(hexTok: string): string | null {
  const clean = hexTok.trim();
  if (!clean || clean.length % BYTE_HEX_CHARS !== 0 || !/^[0-9a-fA-F]+$/.test(clean)) {
    return null;
  }
  const pairs = clean.match(/../g) ?? [];
  return pairs.map((pair) => String.fromCharCode(Number.parseInt(pair, HEX_RADIX))).join('');
}

const WAITTX_UNQUOTED_HEX_INDEX = 4;
const HEX_PREFIX_LEN = 4;

export type TunnelDecodeResult =
  | { readonly ok: true; readonly decoded: string | null }
  | { readonly ok: false };

export function stripTunnelBody(head: string, rawCommand: string): string {
  const trimmed = rawCommand.trim();
  const afterHead = trimmed.slice(head.length).trimStart();
  return afterHead.toUpperCase().startsWith(LOW_PREFIX)
    ? afterHead.slice(LOW_PREFIX.length).trimStart()
    : afterHead;
}

function extractWaitTxPayloadToken(trimmedCmd: string): string | null {
  const quoteParts = trimmedCmd.split('"');
  if (quoteParts.length >= BYTE_HEX_CHARS + 1) {
    return (quoteParts[BYTE_HEX_CHARS] ?? '').trim().split(/\s+/)[0] || null;
  }
  const unquoted = trimmedCmd.split(/\s+/)[WAITTX_UNQUOTED_HEX_INDEX];
  return unquoted ?? null;
}

export function extractTunnelDecodedResult(head: string, rawCommand: string): TunnelDecodeResult {
  const inner = stripTunnelBody(head, rawCommand);
  if (head === 'UARTSEND' || head === 'DIAGWATCH') {
    return { ok: true, decoded: inner };
  }
  if (head === 'PANARSP') {
    const hexTokens = inner
      .split(/\s+/)
      .filter((tok) => tok.length >= HEX_PREFIX_LEN && tok.slice(0, HEX_PREFIX_LEN).toUpperCase() === 'HEX:')
      .map((tok) => decodeStrictHexAsciiPayload(tok.slice(HEX_PREFIX_LEN)));
    if (hexTokens.some((item) => item === null)) {
      return { ok: false };
    }
    const decodedHex = hexTokens.filter((item): item is string => item !== null).join(' ');
    return { ok: true, decoded: decodedHex ? `${inner} ${decodedHex}` : inner };
  }
  if (head === 'UARTTXHEX') {
    const firstTok = inner.split(/\s+/)[0] ?? '';
    if (!firstTok) return { ok: true, decoded: null };
    const up = firstTok.toUpperCase();
    if (up === 'BRK' || up === 'BREAK') return { ok: true, decoded: null };
    const decoded = decodeStrictHexAsciiPayload(firstTok);
    return decoded === null ? { ok: false } : { ok: true, decoded };
  }
  if (head === 'WAITTX') {
    const payloadTok = extractWaitTxPayloadToken(rawCommand.trim());
    if (!payloadTok) return { ok: true, decoded: null };
    const up = payloadTok.toUpperCase();
    if (up === 'BRK' || up === 'BREAK') return { ok: true, decoded: null };
    const decoded = decodeStrictHexAsciiPayload(payloadTok);
    return decoded === null ? { ok: false } : { ok: true, decoded };
  }
  return { ok: true, decoded: null };
}

export function extractTunnelDecodedText(head: string, rawCommand: string): string | null {
  const res = extractTunnelDecodedResult(head, rawCommand);
  return res.ok ? res.decoded : null;
}

export function touchesLethalMmio(upperText: string): boolean {
  const compact = upperText.replace(/_/g, '');
  if (compact.includes('C000100C') || compact.includes('DC0F0000')) {
    return true;
  }
  const lethal0 = SSOT_AM34_BUS_CONSTANTS.lethalMmioRegAddr >>> 0;
  const lethal1 = AM34_LETHAL_SYSCON_ADDR >>> 0;
  const tokens = upperText.split(/[^0-9A-Z_]+/).filter(Boolean);
  return tokens.some((tok, idx) => {
    const addr = parseHexToken(tok);
    if (addr === null) return false;
    const span = parseSpanTokenBytes(tokens[idx + 1]);
    return (
      spanOverlapsRange(addr, span, lethal0, AM34_LETHAL_MMIO_WINDOW_BYTES) ||
      spanOverlapsRange(addr, span, lethal1, AM34_LETHAL_SYSCON_WINDOW_BYTES)
    );
  });
}

function isSa0Sa10SectorToken(rawTok: string): boolean {
  const noUs = rawTok.trim().replace(/[,;]$/, '').replace(/_/g, '').toUpperCase();
  return /^SA([0-9]|10)$/.test(noUs) && Number(noUs.slice(BYTE_HEX_CHARS)) <= SA_END_INDEX;
}

function parseAddrTokenForPolicy(rawTok: string): number | null {
  const noUs = rawTok.trim().replace(/[,;]$/, '').replace(/_/g, '').toUpperCase();
  const rspOpMatch = /^\$?[MX](0X[0-9A-F]{1,8}|[0-9A-F]{8})$/.exec(noUs);
  const afterOp = rspOpMatch ? rspOpMatch[1] : noUs;
  const hasRspPrefix = rspOpMatch !== null;
  const hasDollar = afterOp.startsWith('$');
  const hexRaw = hasDollar ? afterOp.slice(1) : afterOp;
  const hasPrefix = hexRaw.startsWith('0X');
  const hex = hasPrefix ? hexRaw.slice(BYTE_HEX_CHARS) : hexRaw;
  if (!hex || hex.length > HEX32_PAD_WIDTH || !/^[0-9A-F]+$/.test(hex)) {
    return null;
  }
  if (!(hasRspPrefix || hasPrefix || hasDollar || hex.length === MIN_HEX_TOKEN_LEN)) {
    return null;
  }
  return Number.parseInt(hex, HEX_RADIX) >>> 0;
}

function touchesCs0AliasOrStraddle(addr: number, span: number): boolean {
  const start = addr >>> 0;
  const end = start + Math.max(1, span);
  if (end > U32_ADDRESS_SPACE) return true;
  const cachedBase = AM34_FLASH_BUS_BASE >>> 0;
  if (!(start < CS0_APERTURE_END && end > cachedBase)) return false;
  const uncachedBase = AM34_FLASH_UNCACHED_BASE >>> 0;
  const inCached8m = start >= cachedBase && end <= cachedBase + SPANSION_FLASH_SIZE_BYTES;
  const inUncached8m = start >= uncachedBase && end <= uncachedBase + SPANSION_FLASH_SIZE_BYTES;
  return !(inCached8m || inUncached8m);
}

function touchesCriticalIplSpan(addr: number, span: number): boolean {
  const start = addr >>> 0;
  const end = start + Math.max(1, span);
  if (end > U32_ADDRESS_SPACE) return true;
  const cachedBase = AM34_FLASH_BUS_BASE >>> 0;
  const uncachedBase = AM34_FLASH_UNCACHED_BASE >>> 0;
  return (
    (start < cachedBase + SPANSION_IPL_END_OFFSET && end > cachedBase) ||
    (start < uncachedBase + SPANSION_IPL_END_OFFSET && end > uncachedBase)
  );
}

export function textTouchesCriticalIplOrCs0Alias(text: string): boolean {
  const tokens = text.split(/[\s,;:=()[\]<>#"]+/).filter(Boolean);
  return tokens.some((tok, idx) => {
    if (isSa0Sa10SectorToken(tok)) return true;
    const addr = parseAddrTokenForPolicy(tok);
    if (addr === null) return false;
    const span = parseSpanTokenBytes(tokens[idx + 1]);
    return touchesCs0AliasOrStraddle(addr, span) || touchesCriticalIplSpan(addr, span);
  });
}

function isCaseSensitiveRspWriteWord(rawWord: string): boolean {
  if (rawWord.startsWith('$M') || rawWord.startsWith('$X')) {
    return true;
  }
  if (rawWord.startsWith('M') || rawWord.startsWith('X')) {
    const rest = rawWord.slice(1).replace(/^0[xX]/, '').replace(/_/g, '');
    return rest.length >= MIN_HEX_TOKEN_LEN && /^[0-9A-Fa-f]+$/.test(rest);
  }
  return false;
}

export function hasWriteIntent(rawText: string): boolean {
  const trimmed = rawText.trim();
  if (trimmed.startsWith('$')) {
    const body = trimmed.slice(1);
    const bodyUp = body.toUpperCase();
    // Case-sensitive GDB RSP memory write `$M`/`$X` vs read `$m`
    if (
      body.startsWith('M') ||
      body.startsWith('X') ||
      bodyUp.startsWith('VFLASHERASE') ||
      bodyUp.startsWith('VFLASHWRITE') ||
      bodyUp.startsWith('QRCMD')
    ) {
      return true;
    }
  }
  const words = trimmed.split(/[^0-9A-Za-z_$]+/).filter(Boolean);
  return words.some((rawWord, idx) => {
    const upperWord = rawWord.toUpperCase();
    const bareWord = upperWord.startsWith('$') ? upperWord.slice(1) : upperWord;
    return (
      WRITE_PAYLOAD_WORDS.includes(bareWord) ||
      (SINGLE_LETTER_WRITE_VERBS.includes(bareWord) && idx + 1 < words.length) ||
      isCaseSensitiveRspWriteWord(rawWord)
    );
  });
}
