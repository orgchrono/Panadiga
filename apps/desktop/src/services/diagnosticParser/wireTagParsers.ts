/**
 * @file services/diagnosticParser/wireTagParsers.ts
 * @brief Pure decoders for `@PICO_*`, legacy `@P7501_*`, `@PROG`, and `@EVT` telemetry frames.
 */

import type { PicoBootClassSummary, PicoTbusAuditSummary } from '@/models/pico';

const FLASH_MB_16 = 16;
const FLASH_MB_8 = 8;
const FLASH_MB_4 = 4;
const FLASH_MB_2 = 2;
const FLASH_MB_1 = 1;
const DECIMAL_RADIX = 10;
const MILLIVOLTS_PER_VOLT = 1000;
const WIRE_GROUP_KEY = 1;
const WIRE_GROUP_RAW = 2;
const WIRE_GROUP_QUOTED = 3;
const WIRE_BOOL_ZERO = 0;

const FLASH_CHIP_SIZE_RULES: ReadonlyArray<readonly [ReadonlyArray<string>, number]> = Object.freeze([
  [['128N', '16MB'], FLASH_MB_16],
  [['064H', '8MB'], FLASH_MB_8],
  [['032', '320', '4MB'], FLASH_MB_4],
  [['016', '2MB'], FLASH_MB_2],
  [['27V802', '1MB'], FLASH_MB_1],
]);

export interface PicoTaggedWireFrame {
  readonly tag: string;
  readonly summary: string;
  readonly kv: Readonly<Record<string, string>>;
}

export interface ParsedWireProtocolSummary {
  readonly resStatus: string | null;
  readonly resCode: string | null;
  readonly resElapsedUs: number | null;
  readonly identModel: string | null;
  readonly identFlash: string | null;
  readonly identLoader: string | null;
  readonly identVddVolts: number | null;
  readonly identFlashMb: number | null;
  readonly progressSteps: string[];
  readonly wireEvents: string[];
  readonly bootClass: PicoBootClassSummary | null;
  readonly tbusAudit: PicoTbusAuditSummary | null;
  readonly taggedFrames: ReadonlyArray<PicoTaggedWireFrame>;
}

function parseWireKvPairs(rest: string): Readonly<Record<string, string>> {
  const tokenRegex = /([A-Za-z0-9_]+)=("([^"]*)"|\S+)/g;
  const entries = Array.from(rest.matchAll(tokenRegex)).flatMap((match): ReadonlyArray<readonly [string, string]> => {
    const key = match[WIRE_GROUP_KEY];
    if (!key) return [];
    const value = match[WIRE_GROUP_QUOTED] ?? match[WIRE_GROUP_RAW] ?? '';
    return [[key, value]];
  });
  return Object.fromEntries(entries);
}

function parseWireInt(raw: string | undefined): number {
  const n = raw ? Number.parseInt(raw, DECIMAL_RADIX) : NaN;
  return Number.isFinite(n) ? n : WIRE_BOOL_ZERO;
}

function parseWireBool(raw: string | undefined): boolean {
  return parseWireInt(raw) !== WIRE_BOOL_ZERO;
}

function parseCsvHexOps(raw: string | undefined): string[] {
  const trimmed = (raw ?? '').trim();
  if (!trimmed || trimmed.toUpperCase() === 'NONE') return [];
  return trimmed
    .split(',')
    .map(tok => tok.trim())
    .filter(tok => tok.length > WIRE_BOOL_ZERO && tok.toUpperCase() !== 'NONE')
    .map(tok => tok.toUpperCase());
}

function inferFlashMbFromChip(flashPart: string | undefined): number | null {
  const upper = (flashPart ?? '').toUpperCase();
  const matched = FLASH_CHIP_SIZE_RULES.find(([tokens]) => tokens.some(tok => upper.includes(tok)));
  return matched ? matched[1] : null;
}

function formatEvtLine(kv: Readonly<Record<string, string>>): ReadonlyArray<string> {
  const { kind, ...rest } = kv;
  if (!kind) return [];
  const attrs = Object.entries(rest)
    .map(([k, v]) => `${k}=${v}`)
    .join(' ');
  return [attrs ? `${kind} (${attrs})` : kind];
}

function findLastPrefixedLine(
  lines: readonly string[],
  prefixes: readonly string[],
): { line: string; body: string } | undefined {
  return lines.reduce<{ line: string; body: string } | undefined>((acc, candidate) => {
    const matchedPrefix = prefixes.find(prefix => candidate.startsWith(prefix));
    return matchedPrefix ? { line: candidate, body: candidate.slice(matchedPrefix.length) } : acc;
  }, undefined);
}

function findFirstPrefixedLine(lines: readonly string[], prefixes: readonly string[]): string | undefined {
  const matched = lines
    .map(candidate => ({
      candidate,
      prefix: prefixes.find(p => candidate.startsWith(p)),
    }))
    .find(entry => entry.prefix !== undefined);
  return matched?.prefix ? matched.candidate.slice(matched.prefix.length) : undefined;
}

function parseBootClassFrame(lines: readonly string[]): PicoBootClassSummary | null {
  const matched = findLastPrefixedLine(lines, ['@PICO_BOOT_CLASS ', '@P7501_BOOT_CLASS ']);
  if (!matched) return null;
  const kv = parseWireKvPairs(matched.body);
  if (!kv.verdict) return null;
  return {
    verdict: kv.verdict,
    build: kv.build ?? 'UNKNOWN',
    hdd_autoboot: parseWireBool(kv.hdd_autoboot),
    avout_ok: parseWireBool(kv.avout_ok),
    vmute0: parseWireBool(kv.vmute0),
    ntsc: parseWireBool(kv.ntsc),
    rsv_ok: parseWireBool(kv.rsv_ok),
    hdd_fail: parseWireInt(kv.hdd_fail),
    bgo_err: parseWireInt(kv.bgo_err),
    fpc_err: parseWireInt(kv.fpc_err),
    fpc_to: parseWireInt(kv.fpc_to),
    iic_err: parseWireInt(kv.iic_err),
    odd_err: parseWireInt(kv.odd_err),
    op7f_cnt: parseWireInt(kv.op7f_cnt),
    op7f: parseCsvHexOps(kv.op7f),
  };
}

function parseTbusAuditFrame(lines: readonly string[]): PicoTbusAuditSummary | null {
  const matched = findLastPrefixedLine(lines, ['@PICO_TBUS_AUDIT ', '@P7501_TBUS_AUDIT ']);
  if (!matched) return null;
  const kv = parseWireKvPairs(matched.body);
  if (kv.frames === undefined) return null;
  return {
    frames: parseWireInt(kv.frames),
    br_rejected: parseWireInt(kv.br_rejected),
    nak7f: parseWireInt(kv.nak7f),
    ops: parseCsvHexOps(kv.ops),
  };
}

const TAGGED_PREFIX_RULES: ReadonlyArray<readonly [string, string]> = Object.freeze([
  ['@PICO_FRAME ', 'FRAME'],
  ['@PICO_HOTPLUG ', 'HOTPLUG'],
  ['@PICO_LIVE_MAP ', 'LIVE_MAP'],
  ['@PICO_DIAG_DEEP ', 'DIAG_DEEP'],
  ['@PICO_GPS_ENV ', 'GPS_ENV'],
  ['@PICO_ROUTE ', 'ROUTE'],
  ['@PICO_XRAY ', 'XRAY'],
  ['@PICO_SURG ', 'SURG'],
  ['@P7501_FRAME ', 'FRAME'],
  ['@P7501_HOTPLUG ', 'HOTPLUG'],
  ['@P7501_LIVE_MAP ', 'LIVE_MAP'],
  ['@P7501_DIAG_DEEP ', 'DIAG_DEEP'],
  ['@P7501_GPS_ENV ', 'GPS_ENV'],
  ['@P7501_ROUTE ', 'ROUTE'],
  ['@P7501_XRAY ', 'XRAY'],
  ['@P7501_SURG ', 'SURG'],
]);

function parseTaggedWireFrames(lines: readonly string[]): PicoTaggedWireFrame[] {
  return lines.flatMap(line => {
    const matched = TAGGED_PREFIX_RULES.find(([prefix]) => line.startsWith(prefix));
    if (!matched) return [];
    const [prefix, tag] = matched;
    const raw = line.slice(prefix.length).trim();
    const kv = parseWireKvPairs(raw);
    const label = tag === 'FRAME' && kv.type ? `FRAME:${kv.type}` : tag;
    return [{ tag, summary: `${label} (${raw})`, kv }];
  });
}

/**
 * Extracts structured `@PICO_*`, legacy `@P7501_*`, `@PROG`, and `@EVT` frames cleanly.
 */
export function parseWireProtocolSummary(rawOutput: string): ParsedWireProtocolSummary {
  const lines = rawOutput.split(/\r?\n/).map(line => line.trim());
  const lastRes = findLastPrefixedLine(lines, ['@PICO_RES ', '@P7501_RES ']);
  const resKv = lastRes ? parseWireKvPairs(lastRes.body) : {};
  const elapsed = resKv.elapsed_us ? Number.parseInt(resKv.elapsed_us, DECIMAL_RADIX) : NaN;

  const identBody = findFirstPrefixedLine(lines, ['@PICO_IDENT ', '@P7501_IDENT ']);
  const identKv = identBody ? parseWireKvPairs(identBody) : {};
  const vddMv = identKv.vdd_mv ? Number.parseInt(identKv.vdd_mv, DECIMAL_RADIX) : NaN;

  const progressSteps = lines
    .filter(line => line.startsWith('@PROG '))
    .flatMap(line => {
      const kv = parseWireKvPairs(line.slice('@PROG '.length));
      return kv.step ? [`${kv.step}${kv.msg ? ` ${kv.msg}` : ''}`] : [];
    });

  const bootClass = parseBootClassFrame(lines);
  const tbusAudit = parseTbusAuditFrame(lines);
  const taggedFrames = parseTaggedWireFrames(lines);
  const evtLabels = lines
    .filter(line => line.startsWith('@EVT '))
    .flatMap(line => formatEvtLine(parseWireKvPairs(line.slice('@EVT '.length))));
  const wireEvents = [
    ...evtLabels,
    ...(bootClass
      ? [
          `BOOT_CLASS (verdict=${bootClass.verdict} build=${bootClass.build} avout_ok=${bootClass.avout_ok ? '1' : '0'} fpc_err=${bootClass.fpc_err} bgo_err=${bootClass.bgo_err})`,
        ]
      : []),
    ...(tbusAudit
      ? [
          `TBUS_AUDIT (frames=${tbusAudit.frames} br_rejected=${tbusAudit.br_rejected} nak7f=${tbusAudit.nak7f})`,
        ]
      : []),
    ...taggedFrames.map(frame => frame.summary),
  ];

  return {
    resStatus: resKv.status ?? null,
    resCode: resKv.code ?? null,
    resElapsedUs: Number.isFinite(elapsed) ? elapsed : null,
    identModel: identKv.model ?? null,
    identFlash: identKv.flash ?? null,
    identLoader: identKv.loader ?? null,
    identVddVolts: Number.isFinite(vddMv) && vddMv > 0 ? vddMv / MILLIVOLTS_PER_VOLT : null,
    identFlashMb: inferFlashMbFromChip(identKv.flash),
    progressSteps,
    wireEvents,
    bootClass,
    tbusAudit,
    taggedFrames,
  };
}
