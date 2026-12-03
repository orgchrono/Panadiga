import { z } from 'zod';
import type {
  CodebookReport,
  CryptanalysisReport,
  DriveWriteReport,
  ExtrheadUnpackReport,
  FrmPackReport,
  FrmTocDumpReport,
  HddAnalysisReport,
  MainCapacityInspectionReport,
  MainCapacityPatchReport,
  MeihdfsAllocationReport,
  PartitionExtractionManifest,
  PhysicalDriveInfo,
} from '@/models';
import {
  arrayContractSchema,
  booleanSchema,
  finiteNumberSchema,
  objectContractSchema,
  stringSchema,
} from './helpers';

export const hddAnalysisReportSchema = objectContractSchema<HddAnalysisReport>({
  image_path: 'string',
  file_size_bytes: 'number',
  total_sectors: 'number',
  global_md5: 'string',
  global_sha256: 'string',
  mbr_tables: 'object',
  allocation_and_journal: 'object',
  partitions: 'array',
  density_map: 'array',
});

export const meihdfsAllocationReportSchema = objectContractSchema<MeihdfsAllocationReport>({
  source_path: 'string',
  is_full_hdd_image: 'boolean',
  is_mirror_verified: 'boolean',
  descriptors_sha256: 'string',
  total_records: 'number',
  tag_distribution: 'object',
  records: 'array',
  extents: 'array',
  journal_blocks: 'array',
});

export const partitionExtractionManifestSchema = objectContractSchema<PartitionExtractionManifest>({
  timestamp: 'string',
  sourceImage: 'string',
  outputDirectory: 'string',
  manifestSha256Sums: 'string',
  extractedPartitions: 'array',
});

export const mainCapacityInspectionSchema = objectContractSchema<MainCapacityInspectionReport>({
  input_path: 'string',
  container_format: 'string',
  raw_main_size: 'number',
  raw_main_sha256: 'string',
  is_dynamic_unclamped: 'boolean',
  rtsd_presets: 'array',
});

export const mainCapacityPatchSchema = objectContractSchema<MainCapacityPatchReport>({
  input_path: 'string',
  output_path: 'string',
  container_format: 'string',
  mode: 'string',
  applied_blocks_2kb: 'number',
  original_sha256: 'string',
  patched_sha256: 'string',
  inspection_before: 'object',
  inspection_after: 'object',
});

export const physicalDriveListSchema = arrayContractSchema<PhysicalDriveInfo>({
  device_path: 'string',
  display_name: 'string',
  size_bytes: 'number',
  size_gb: 'number',
  is_system_drive: 'boolean',
  safe_to_write: 'boolean',
});

export const driveWriteReportSchema: z.ZodType<DriveWriteReport> = z.object({
  device_path: stringSchema,
  operation: stringSchema,
  bytes_written: finiteNumberSchema,
  sectors_written: finiteNumberSchema,
  success: booleanSchema,
  message: stringSchema,
});

export const cryptanalysisReportSchema = objectContractSchema<CryptanalysisReport>({
  frm_file: 'string',
  file_size_bytes: 'number',
  global_entropy: 'number',
  md5: 'string',
  sha256: 'string',
  top_blocks: 'array',
  toc_analysis: 'object',
  hdd_correlations: 'array',
  is_ecb_leak_confirmed: 'boolean',
});

export const frmTocDumpReportSchema = objectContractSchema<FrmTocDumpReport>({
  frm_file: 'string',
  file_size_bytes: 'number',
  toc_format: 'string',
  global_header_hex: 'string',
  toc_entries: 'array',
  decrypted_toc: 'array',
  modules: 'array',
  toc_invariants_valid: 'boolean',
});

export const codebookReportSchema = objectContractSchema<CodebookReport>({
  frm_file: 'string',
  total_64bit_blocks_analyzed: 'number',
  unique_blocks: 'number',
  dictionary: 'array',
  is_ecb_leak_confirmed: 'boolean',
  cross_medium_key_identity_proven: 'boolean',
});

export const frmPackReportSchema = objectContractSchema<FrmPackReport>({
  mode: 'string',
  total_bytes: 'number',
  toc_region_size: 'number',
  modules: 'array',
});

export const extrheadUnpackReportSchema = objectContractSchema<ExtrheadUnpackReport>({
  file_path: 'string',
  header: 'object',
  decompressed_bytes: 'number',
  calculated_checksum_hex: 'string',
  header_checksum_hex: 'string',
  checksum_valid: 'boolean',
  footer_present: 'boolean',
});
