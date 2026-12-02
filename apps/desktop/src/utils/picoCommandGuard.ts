/**
 * @file utils/picoCommandGuard.ts
 * @brief Pure SSOT-backed interactive Pico command validator for USB CDC, Android USB-OTG, and BLE NUS.
 */

import {
  PICO_ASCII_PRINTABLE_MIN,
  PICO_ASCII_PRINTABLE_MAX,
  PICO_CLI_LINE_MAX_CHARS,
  PICO_CONSOLE_ALIAS_COMMANDS,
} from '@/constants';
import { PICO_COMMAND_IDS } from '@/models/generated/ssot';
import {
  extractTunnelDecodedResult,
  hasWriteIntent,
  isCriticalIplToken,
  stripTunnelBody,
  touchesLethalMmio,
} from './picoCommandTokens';

const UPPER_NOR_GATED_VERBS: readonly string[] = ['FAST_WRITE', 'FAST_ERASE'];
const WRITE_VERBS: readonly string[] = ['FAST_WRITE', 'FAST_ERASE', 'ERASE', 'WRITEMEM'];
const UART_TUNNEL_VERBS: readonly string[] = [
  'UARTSEND',
  'UARTTXHEX',
  'WAITTX',
  'PANARSP',
  'DIAGWATCH',
];
const ALWAYS_NONCE_VERBS: readonly string[] = [
  'FAST_WRITE',
  'FAST_ERASE',
  'ERASE',
  'WRITEMEM',
  'JOB',
  'SURG',
  'BLE_NOR_AUTH',
  'BOOTSEL',
  'PROBE_CFG',
  'GDB',
  'BRIDGE',
  'BREAK_IN',
  'BOOT_PROFILE',
  'RESET',
  'ENGAGE',
];
const VAULT_RO_SUBS: readonly string[] = ['STATUS', 'LIST', 'VERIFY', 'DUMP'];
const EEPROM_RO_SUBS: readonly string[] = ['INFO', 'READ'];
const PAYLOAD_RO_SUBS: readonly string[] = ['LIST', 'INFO', 'SHOW'];
const RECIPE_RO_SUBS: readonly string[] = ['STATUS', 'LIST', 'INFO'];

export type PicoCommandGuardReason =
  | 'empty'
  | 'ascii'
  | 'catalog'
  | 'lethal_mmio'
  | 'ipl_ro'
  | 'upper_nor_confirm';

export const PICO_GUARD_ERROR_KEYS = {
  ascii: 'errors.serial.blockedCommandAscii',
  catalog: 'errors.serial.blockedCommandCatalog',
  lethal_mmio: 'errors.serial.blockedCommandLethal',
  ipl_ro: 'errors.serial.blockedCommandIpl',
  upper_nor_confirm: 'errors.serial.blockedCommandUpperNor',
} as const satisfies Readonly<
  Record<
    Exclude<PicoCommandGuardReason, 'empty'>,
    | 'errors.serial.blockedCommandAscii'
    | 'errors.serial.blockedCommandCatalog'
    | 'errors.serial.blockedCommandLethal'
    | 'errors.serial.blockedCommandIpl'
    | 'errors.serial.blockedCommandUpperNor'
  >
>;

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

  const tunnelRes = UART_TUNNEL_VERBS.includes(head)
    ? extractTunnelDecodedResult(head, trimmed)
    : ({ ok: true, decoded: null } as const);
  if (!tunnelRes.ok) {
    return { ok: false, reason: 'ascii', head };
  }
  const decoded = tunnelRes.decoded;
  if (touchesLethalMmio(upper) || (decoded !== null && touchesLethalMmio(decoded.toUpperCase()))) {
    return { ok: false, reason: 'lethal_mmio', head };
  }

  const isSectorPatch = head === 'SECTOR' && tokens[1] === 'PATCH';
  if ((UPPER_NOR_GATED_VERBS.includes(head) || isSectorPatch) && !tokens.includes('CONFIRM_UPPER_NOR')) {
    return { ok: false, reason: 'upper_nor_confirm', head };
  }
  if ((WRITE_VERBS.includes(head) || isSectorPatch) && tokens.slice(1).some(isCriticalIplToken)) {
    return { ok: false, reason: 'ipl_ro', head };
  }

  const tunnelTargets = [stripTunnelBody(head, trimmed), decoded].filter(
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

  if (UART_TUNNEL_VERBS.includes(head)) {
    const rest = trimmed.slice(head.length).trimStart();
    return { ok: true, command: rest ? `${head} ${rest}` : head };
  }
  return { ok: true, command: upper };
}

/**
 * Mirrors Rust `interactive_pico_command_requires_nonce` 1-to-1 so read-only commands stay nonce-free
 * while mutating/reboot commands require an explicit canonical Plano B operation nonce.
 */
export function interactivePicoCommandRequiresNonce(validatedCmd: string): boolean {
  const trimmed = validatedCmd.trim();
  const tokens = trimmed.toUpperCase().split(/\s+/);
  const head = tokens[0] ?? '';
  const arg1 = tokens[1];
  if (ALWAYS_NONCE_VERBS.includes(head)) return true;
  if (head === 'VAULT') return arg1 !== undefined && !VAULT_RO_SUBS.includes(arg1);
  if (head === 'EEPROM') return arg1 === undefined || !EEPROM_RO_SUBS.includes(arg1);
  if (head === 'PAYLOAD') return arg1 !== undefined && !PAYLOAD_RO_SUBS.includes(arg1);
  if (head === 'RECIPE') return arg1 !== undefined && !RECIPE_RO_SUBS.includes(arg1);
  if (head === 'SECTOR' && arg1 === 'PATCH') return true;
  if (head === 'BLACKBOX') return tokens.slice(1).some((t) => t === 'CLEAR' || t === 'SNAP');
  if (head === 'JIGPIN') return tokens.slice(1).includes('LOW');
  if (UART_TUNNEL_VERBS.includes(head)) {
    const inner = stripTunnelBody(head, trimmed);
    const decodedRes = extractTunnelDecodedResult(head, trimmed);
    if (!decodedRes.ok) return true;
    return hasWriteIntent(inner) || (decodedRes.decoded !== null && hasWriteIntent(decodedRes.decoded));
  }
  return false;
}
