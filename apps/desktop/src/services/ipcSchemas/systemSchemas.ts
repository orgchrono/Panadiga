import { z } from 'zod';
import type {
  Am34BootLogReport,
  EngineeringDocEntry,
  HardwareSsotSpec,
  HexDumpRow,
  LauncherInstallReport,
  ManualSearchResult,
  NdbDdResult,
  NdbLogReplaySummary,
  RagQueryResult,
  RollbackReport,
  ServiceManualCatalogItem,
  SiliconBarrierCheck,
  SystemOverview,
  VolatileDiffEntry,
  VolatileDiffReport,
} from '@/models';
import {
  arrayContractSchema,
  booleanSchema,
  finiteNumberSchema,
  numberListSchema,
  objectContractSchema,
  stringSchema,
} from './helpers';

export const siliconBarrierCheckSchema: z.ZodType<SiliconBarrierCheck> = z.object({
  allowed: booleanSchema,
  normalizedAddrHex: stringSchema,
  reason: stringSchema,
});

const volatileDiffEntrySchema: z.ZodType<VolatileDiffEntry> = z.object({
  addr: finiteNumberSchema,
  before: finiteNumberSchema,
  after: finiteNumberSchema,
});

export const volatileDiffEntryListSchema: z.ZodType<VolatileDiffEntry[]> =
  z.array(volatileDiffEntrySchema);

export const ndbDdResultSchema: z.ZodType<NdbDdResult> = z.object({
  base_va: finiteNumberSchema,
  words: numberListSchema,
  bytes: numberListSchema,
});

export const ndbLogReplaySummarySchema = objectContractSchema<NdbLogReplaySummary>({
  source_name: 'string',
  dd_reads: 'array',
  write_echoes: 'array',
  standby_gate_tripped: 'boolean',
  cleaned_preview: 'string',
});

export const volatileDiffReportSchema: z.ZodType<VolatileDiffReport> = z.object({
  changes: volatileDiffEntryListSchema,
  before_snapshots: z.array(ndbDdResultSchema),
  after_snapshots: z.array(ndbDdResultSchema),
});

export const rollbackReportSchema: z.ZodType<RollbackReport> = z.object({
  restored_ops: finiteNumberSchema,
  restored_bytes: finiteNumberSchema,
  verified_clean: booleanSchema,
});

export const systemOverviewSchema = objectContractSchema<SystemOverview>({
  product_model: 'string',
  soc_processor: 'string',
  core_architecture: 'string',
  os_system: 'string',
  flash_rom: 'string',
  hdd_specs: 'string',
  optical_drive: 'string',
  debug_port: 'string',
  error_code: 'string',
  error_description: 'string',
  firmware_version: 'string',
  binaries: 'array',
});

export const hardwareSsotSpecSchema = objectContractSchema<HardwareSsotSpec>({
  thresholds: 'object',
  usb_ids: 'object',
  indexed_manuals_count: 'number',
  pinout: 'array',
  breakin_modes: 'array',
  flash_geometries: 'array',
  memory_regions: 'array',
  pico_commands: 'array',
});

export const serviceManualCatalogListSchema = arrayContractSchema<ServiceManualCatalogItem>({
  file_name: 'string',
  relative_path: 'string',
  size_bytes: 'number',
  formatted_size: 'string',
});

export const manualSearchResultListSchema = arrayContractSchema<ManualSearchResult>({
  file_name: 'string',
  file_path: 'string',
  total_pages: 'number',
  title: 'string',
  category: 'string',
  total_match_count: 'number',
  matches: 'object',
  snippets: 'array',
});

export const ragQueryResultSchema = objectContractSchema<RagQueryResult>({
  query: 'string',
  answer: 'string',
  confidence: 'number',
  groundedness_score: 'number',
  is_abstained: 'boolean',
  citations: 'array',
  safety: 'object',
  critic: 'object',
  retrieved_chunks_count: 'number',
  execution_time_ms: 'number',
});

export const engineeringDocListSchema = arrayContractSchema<EngineeringDocEntry>({
  locale: 'string',
  file_name: 'string',
  relative_path: 'string',
  title: 'string',
  size_bytes: 'number',
});

export const am34BootLogReportSchema = objectContractSchema<Am34BootLogReport>({
  sdcd_errors: 'array',
  drive_error_codes: 'array',
  sense_packets: 'array',
  dump_line_count: 'number',
  panarsp_summaries: 'array',
  notes: 'array',
});

export const hexDumpRowListSchema = arrayContractSchema<HexDumpRow>({
  offset: 'number',
  offset_hex: 'string',
  bytes: 'array',
  hex_part1: 'string',
  hex_part2: 'string',
  ascii: 'string',
});

export const launcherInstallReportSchema: z.ZodType<LauncherInstallReport> = z.object({
  platform: stringSchema,
  desktop_entry_path: stringSchema,
  icon_path: stringSchema.nullish(),
  shortcut_path: stringSchema.nullish(),
  created: booleanSchema,
  message: stringSchema,
});
