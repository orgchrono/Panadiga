/**
 * @file utils/sc0BridgeGuard.ts
 * @brief Closed ADT validation for SC0 Bridge `bootMode` and `~~~` CLI escape framing parity with Rust.
 */

const MAX_JIG_HOLD_MS = 60_000;
const DECIMAL_RADIX = 10;
const HEX_RADIX = 16;
const BYTE_HEX_CHARS = 2;
const BYTE_MASK = 0xff;
const ESCAPE_TILDE_COUNT = 3;
const SPACE_ASCII_MAX = 0x20;
const DEL_ASCII = 0x7f;

export interface Sc0EscapeScanState {
  readonly nextTildes: number;
  readonly sawEscape: boolean;
  readonly hasEscapeTail: boolean;
}

export type Sc0BridgeBootModeValidationResult =
  | { readonly ok: true; readonly normalizedMode: string }
  | { readonly ok: false; readonly reason: 'control_char' | 'jig_range' | 'unknown' };

/** Mirrors Rust `parse_sc0_bridge_boot_mode` strictly (PASSIVE, NORMAL, NOPULL, JIG, JIG:<1..60000>). */
export function parseSc0BridgeBootModeClient(
  raw?: string | null,
): Sc0BridgeBootModeValidationResult {
  const trimmed = (raw ?? '').trim();
  if (!trimmed) {
    return { ok: true, normalizedMode: 'PASSIVE' };
  }
  const hasControlOrWhitespace = [...trimmed].some((ch) => {
    const code = ch.charCodeAt(0);
    return code <= SPACE_ASCII_MAX || code === DEL_ASCII;
  });
  if (hasControlOrWhitespace) {
    return { ok: false, reason: 'control_char' };
  }
  const upper = trimmed.toUpperCase();
  if (upper === 'PASSIVE' || upper === 'NORMAL' || upper === 'NOPULL' || upper === 'JIG') {
    return { ok: true, normalizedMode: upper };
  }
  if (upper.startsWith('JIG:')) {
    const msRaw = upper.slice('JIG:'.length);
    if (!/^[0-9]+$/.test(msRaw)) {
      return { ok: false, reason: 'jig_range' };
    }
    const ms = Number.parseInt(msRaw, DECIMAL_RADIX);
    if (!Number.isInteger(ms) || ms <= 0 || ms > MAX_JIG_HOLD_MS) {
      return { ok: false, reason: 'jig_range' };
    }
    return { ok: true, normalizedMode: `JIG:${ms}` };
  }
  return { ok: false, reason: 'unknown' };
}

function decodeHexPayloadPreview(rawHex: string): string | null {
  const cleaned = rawHex
    .trim()
    .split(/\s+/)
    .map(tok => tok.replace(/^0[xX]/, ''))
    .join('')
    .replace(/[:\-,_]/g, '');
  if (!cleaned || cleaned.length % BYTE_HEX_CHARS !== 0 || !/^[0-9a-fA-F]+$/.test(cleaned)) {
    return null;
  }
  const pairs = cleaned.match(/../g) ?? [];
  return pairs.map(pair => String.fromCharCode(Number.parseInt(pair, HEX_RADIX))).join('');
}

function computeRspChecksumHex(payload: string): string {
  const bytes = new TextEncoder().encode(payload);
  const sum = bytes.reduce((acc, byte) => (acc + byte) & BYTE_MASK, 0);
  return sum.toString(HEX_RADIX).padStart(BYTE_HEX_CHARS, '0');
}

/** Encodes a raw SC0 payload preview identically to Rust `encode_bridge_input` for preflight/mock checks. */
export function encodeSc0BridgePayloadPreview(inputMode: string, payload: string): string {
  const mode = inputMode.trim().toLowerCase();
  if (mode === 'line' || mode === 'cmd') {
    return `${payload.replace(/[\r\n]+$/, '')}\r`;
  }
  if (mode === 'hex') {
    return decodeHexPayloadPreview(payload) ?? '';
  }
  if (mode === 'rsp') {
    const trimmed = payload.trim();
    return trimmed ? `$${trimmed}#${computeRspChecksumHex(trimmed)}` : '';
  }
  return payload;
}

/** Pure functional cross-chunk scanner tracking `'~~~'` escapes and trailing bytes across TX frames. */
export function scanSc0BridgeChunkForEscapeTail(
  prevTildes: number,
  encoded: string,
): Sc0EscapeScanState {
  return [...encoded].reduce<Sc0EscapeScanState>(
    (acc, ch) => {
      if (acc.hasEscapeTail) {
        return acc;
      }
      if (acc.sawEscape) {
        return { nextTildes: acc.nextTildes, sawEscape: true, hasEscapeTail: true };
      }
      if (ch === '~') {
        const run = acc.nextTildes + 1;
        return run >= ESCAPE_TILDE_COUNT
          ? { nextTildes: 0, sawEscape: true, hasEscapeTail: false }
          : { nextTildes: run, sawEscape: false, hasEscapeTail: false };
      }
      return { nextTildes: 0, sawEscape: false, hasEscapeTail: false };
    },
    { nextTildes: prevTildes, sawEscape: false, hasEscapeTail: false },
  );
}

/** Returns true if an SC0 Bridge payload contains `~~~` combined with trailing/surrounding bytes. */
export function hasSc0BridgeEscapeSequence(inputMode: string, payload: string): boolean {
  const encoded = encodeSc0BridgePayloadPreview(inputMode, payload);
  return encoded !== '~~~' && encoded.includes('~~~');
}
