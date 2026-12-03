import { z } from 'zod';
import type { NvramCleanReport, PreWriteGateReport } from '@/models';

export type ContractFieldKind = 'string' | 'number' | 'boolean' | 'array' | 'object' | 'nullableObject';
export type ContractFieldMap = Readonly<Record<string, ContractFieldKind>>;

export const stringSchema: z.ZodType<string> = z.string();
export const stringListSchema: z.ZodType<string[]> = z.array(z.string());
export const finiteNumberSchema: z.ZodType<number> = z.number().finite();
export const numberListSchema: z.ZodType<number[]> = z.array(finiteNumberSchema);
export const booleanSchema: z.ZodType<boolean> = z.boolean();
export const unknownSchema: z.ZodType<unknown> = z.unknown();

const plainRecordSchema = z.record(z.string(), z.unknown());

export function optionalNullish<T>(schema: z.ZodType<T>): z.ZodType<T | undefined> {
  return schema.nullish().transform((val) => (val === null || val === undefined ? undefined : val));
}

function matchesContractKind(value: unknown, kind: ContractFieldKind): boolean {
  if (kind === 'string') return typeof value === 'string';
  if (kind === 'number') return typeof value === 'number' && Number.isFinite(value);
  if (kind === 'boolean') return typeof value === 'boolean';
  if (kind === 'array') return Array.isArray(value);
  if (kind === 'nullableObject') {
    return value === null || (typeof value === 'object' && !Array.isArray(value));
  }
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function validateRecordContract(val: unknown, requiredFields: ContractFieldMap): boolean {
  const parsed = plainRecordSchema.safeParse(val);
  if (!parsed.success) return false;
  return Object.entries(requiredFields).every(([key, kind]) =>
    matchesContractKind(parsed.data[key], kind),
  );
}

export function objectContractSchema<T extends object>(
  requiredFields: ContractFieldMap,
): z.ZodType<T> {
  return z.custom<T>((val) => validateRecordContract(val, requiredFields), {
    message: 'INVALID_OBJECT_CONTRACT',
  });
}

export function arrayContractSchema<T extends object>(
  requiredFields: ContractFieldMap,
): z.ZodType<T[]> {
  return z.array(objectContractSchema<T>(requiredFields));
}

export const preWriteGateSchema: z.ZodType<PreWriteGateReport> = z.object({
  passed: booleanSchema,
  artifactKind: stringSchema,
  artifactSha256: stringSchema,
  iplUntouched: booleanSchema,
  lethalMmioBlocked: booleanSchema,
  executedSteps: finiteNumberSchema,
  checks: z.array(
    z.object({
      id: stringSchema,
      passed: booleanSchema,
      detail: stringSchema,
    }),
  ),
  notes: stringListSchema,
});

export const nvramCleanReportSchema: z.ZodType<NvramCleanReport> = z.object({
  input_file: stringSchema,
  output_file: stringSchema,
  backup_file: stringSchema,
  original_md5: stringSchema,
  original_sha256: stringSchema,
  clean_md5: stringSchema,
  clean_sha256: stringSchema,
  total_flash_bytes: finiteNumberSchema,
  nvram_offset_start: finiteNumberSchema,
  nvram_offset_end: finiteNumberSchema,
  nvram_non_ff_bytes: finiteNumberSchema,
  nvram_non_zero_bytes: finiteNumberSchema,
  microsectors: z.array(
    z.object({
      sector_name: stringSchema,
      offset: finiteNumberSchema,
      active_bytes: finiteNumberSchema,
      total_bytes: finiteNumberSchema,
      header_hex: stringSchema,
    }),
  ),
  bootloader_immutable: booleanSchema,
});
