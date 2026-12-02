import { z } from 'zod';
import type {
  BgoAuditSourceMode,
  BgoMode,
  DavisChannelId,
  DavisDriveSelector,
  FrmPackMode,
  HddCapacityTargetOption,
  MainPassthroughMode,
  MatshitaBootScenario,
  NorSliceKind,
  PicoCommandCategory,
  PicoUf2Variant,
  Sc0BridgeInputMode,
  SdLoaderProfile,
  TbcApplianceMode,
} from '@/models';
import type { LbsRegionPresetSlug, TvStandardSlug } from '@/constants';
import type {
  DynamicKeymapProfile,
  DynamicRemoteKey,
  KeyProtocol,
  KeySection,
  KeyTone,
  PanasonicCategory,
} from '@/models/ir';

/** Narrows an unknown value to a plain string-keyed dictionary. */
export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** Reads an optional string property safely from an unknown record. */
export function readStringProp(record: Record<string, unknown>, key: string): string | undefined {
  const value = record[key];
  return typeof value === 'string' ? value : undefined;
}

/** Reads an optional finite number property safely from an unknown record. */
export function readNumberProp(record: Record<string, unknown>, key: string): number | undefined {
  const value = record[key];
  return typeof value === 'number' && Number.isFinite(value) ? value : undefined;
}

/** Reads an optional boolean property safely from an unknown record. */
export function readBooleanProp(record: Record<string, unknown>, key: string): boolean | undefined {
  const value = record[key];
  return typeof value === 'boolean' ? value : undefined;
}

/** Parses JSON and validates its runtime shape using a strict predicate before returning. */
export function safeParseJson<T>(
  raw: string,
  guard: (value: unknown) => value is T,
  fallback: T,
): T {
  try {
    const parsed: unknown = JSON.parse(raw);
    return guard(parsed) ? parsed : fallback;
  } catch {
    return fallback;
  }
}

/** Parses JSON and validates via a canonical Zod schema, falling back safely on invalid input. */
export function safeParseWithSchema<T>(raw: string, schema: z.ZodType<T>, fallback: T): T {
  try {
    const parsed: unknown = JSON.parse(raw);
    const result = schema.safeParse(parsed);
    return result.success ? result.data : fallback;
  } catch {
    return fallback;
  }
}

/** Builds a runtime narrowing predicate for closed string literal unions (zero unsafe `as` casts). */
export function oneOfGuard<const T extends readonly string[]>(
  allowed: T,
): (value: unknown) => value is T[number] {
  return (value: unknown): value is T[number] =>
    typeof value === 'string' && allowed.some(item => item === value);
}

export const isFrmPackMode: (value: unknown) => value is FrmPackMode = oneOfGuard([
  'sd',
  'dvd',
  'digadiag',
] as const);

export const isPicoUf2Variant: (value: unknown) => value is PicoUf2Variant = oneOfGuard([
  'unified',
  'rp2040',
  'rp2350',
] as const);

export const isPicoCommandCategory: (value: unknown) => value is PicoCommandCategory = oneOfGuard([
  'electrical',
  'ocd_flash',
  'uart_fmu',
  'probe',
] as const);

export const isSc0BridgeInputMode: (value: unknown) => value is Sc0BridgeInputMode = oneOfGuard([
  'text',
  'line',
  'hex',
  'rsp',
] as const);

export const isMatshitaBootScenario: (value: unknown) => value is MatshitaBootScenario =
  oneOfGuard([
    'healthy_with_disc',
    'unlock_disc_frm',
    'tray_cannot_close_80045300',
    'laser_apc_failure_80040904',
  ] as const);

export const isBgoMode: (value: unknown) => value is BgoMode = oneOfGuard([
  'auto_format',
  'bypass',
  'uart_monitor',
  'factory',
] as const);

export const isMainPassthroughMode: (value: unknown) => value is MainPassthroughMode = oneOfGuard([
  'av_passthrough',
  'factory_original',
] as const);

export const isSdLoaderProfile: (value: unknown) => value is SdLoaderProfile = oneOfGuard([
  'ver061',
  'ver063',
] as const);

export const isTvStandardSlug: (value: unknown) => value is TvStandardSlug = oneOfGuard([
  'ntsc',
  'pal_m',
  'pal',
  'secam',
] as const);

export const isLbsRegionPresetSlug: (value: unknown) => value is LbsRegionPresetSlug = oneOfGuard([
  'br_pal_m_r4',
  'us_ntsc_r1',
  'eu_pal_r2',
  'custom_inspected',
] as const);

export const isTbcApplianceMode: (value: unknown) => value is TbcApplianceMode = oneOfGuard([
  'digadiag_ram_tbc',
  'experimental_sd_ram_chainload',
] as const);

export const isNorSliceKind: (value: unknown) => value is NorSliceKind = oneOfGuard([
  'full',
  'bgo',
  'nvram',
  'loader',
  'custom',
] as const);

export const isBgoAuditSourceMode: (value: unknown) => value is BgoAuditSourceMode = oneOfGuard([
  'DUMP_FILE',
  'LIVE_PICO',
] as const);

export const isDavisChannelId: (value: unknown) => value is DavisChannelId = oneOfGuard([
  'ch0',
  'ch1',
] as const);

export const isDavisDriveSelector: (value: unknown) => value is DavisDriveSelector = oneOfGuard([
  'master',
  'slave',
] as const);

export const isHddCapacityTargetOption: (value: unknown) => value is HddCapacityTargetOption =
  oneOfGuard(['dynamic', '250', '400', '300', '200', '160', '120', '80'] as const);

export const isIrKeySection: (value: unknown) => value is KeySection = oneOfGuard([
  'POWER_INPUT',
  'NAVIGATION',
  'TRANSPORT',
  'TUNING_AUDIO',
  'NUMERIC',
  'RECORDING_EDIT',
  'CUSTOM',
] as const);

export const isIrKeyProtocol: (value: unknown) => value is KeyProtocol = oneOfGuard([
  'KASEIKYO',
  'PRONTO_RAW',
] as const);

export const isIrKeyTone: (value: unknown) => value is KeyTone = oneOfGuard([
  'NEUTRAL',
  'PRIMARY',
  'INFO',
  'SUCCESS',
  'WARNING',
  'DANGER',
  'DANGER_DARK',
  'ACCENT',
] as const);

export const isPanasonicCategory: (value: unknown) => value is PanasonicCategory = oneOfGuard([
  'ALL',
  'DIGA',
  'COMBO',
  'VCR',
  'DVD',
  'TV',
  'AUDIO',
  'STB',
  'PROJ',
  'AC',
  'OTHER',
] as const);

function isFiniteIrNumber(value: unknown): value is number {
  return typeof value === 'number' && Number.isFinite(value);
}

export function isDynamicRemoteKey(value: unknown): value is DynamicRemoteKey {
  if (!isRecord(value)) return false;
  const hasBasicText =
    typeof value.id === 'string' &&
    typeof value.label === 'string' &&
    typeof value.wire_preview === 'string';
  const hasNums =
    isFiniteIrNumber(value.device) &&
    isFiniteIrNumber(value.subdevice) &&
    isFiniteIrNumber(value.obc);
  const hasBooleans =
    typeof value.respect_remote_mode === 'boolean' &&
    typeof value.confirm_required === 'boolean';
  const validPronto =
    value.pronto_hex === undefined || value.pronto_hex === null || typeof value.pronto_hex === 'string';
  return (
    hasBasicText &&
    hasNums &&
    hasBooleans &&
    validPronto &&
    isIrKeySection(value.section) &&
    isIrKeyProtocol(value.protocol) &&
    isIrKeyTone(value.tone)
  );
}

export function isDynamicKeymapProfile(value: unknown): value is DynamicKeymapProfile {
  return (
    isRecord(value) &&
    typeof value.id === 'string' &&
    typeof value.name === 'string' &&
    typeof value.source_codeset_id === 'string' &&
    isPanasonicCategory(value.category) &&
    typeof value.is_user_modified === 'boolean' &&
    Array.isArray(value.keys) &&
    value.keys.every(isDynamicRemoteKey)
  );
}

export function isDynamicKeymapProfileArray(value: unknown): value is DynamicKeymapProfile[] {
  return Array.isArray(value) && value.every(isDynamicKeymapProfile);
}
