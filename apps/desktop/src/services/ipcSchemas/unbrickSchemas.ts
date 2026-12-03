import { z } from 'zod';
import type {
  BootSequenceReport,
  FrmModuleExtractionReport,
  FrmUnlockVerificationSummary,
  MainPassthroughReport,
  MainPassthroughRspPlan,
  MatshitaInjectWriteResult,
  NorDumperStubResult,
  PackUnlockFrmResult,
  SdCardCreatorReport,
  SdDiskInspectionReport,
  SdMediaVerificationReport,
  SdTargetDriveInfo,
  SdUnbrickKitReport,
  SerialCliResponse,
  UnbrickWorkspaceReport,
} from '@/models';
import {
  arrayContractSchema,
  booleanSchema,
  finiteNumberSchema,
  objectContractSchema,
  stringListSchema,
  stringSchema,
} from './helpers';

export const sdMediaVerificationSchema = objectContractSchema<SdMediaVerificationReport>({
  sd_root_dir: 'string',
  overall_status: 'string',
  digadiag_present: 'boolean',
  digadiag_exact_size_ok: 'boolean',
  pana_sd_present: 'boolean',
  pana_sd_toc_entries: 'number',
  pana_sd_list_sums_ok: 'boolean',
  checks: 'array',
});

export const unbrickWorkspaceReportSchema = objectContractSchema<UnbrickWorkspaceReport>({
  workspace_root: 'string',
  rsp_plan: 'object',
  hardware_facts: 'array',
});

export const sdUnbrickKitReportSchema = objectContractSchema<SdUnbrickKitReport>({
  output_dir: 'string',
  prog061_source: 'string',
  bgo_mode_applied: 'string',
  digadiag_path: 'string',
  digadiag_sha256: 'string',
  sha256sums_path: 'string',
  verification: 'object',
});

export const sdDiskInspectionReportSchema = objectContractSchema<SdDiskInspectionReport>({
  target: 'string',
  partition_scheme: 'string',
  mbr_partitions: 'array',
  root_files_sample: 'array',
  digadiag_payload_verified: 'boolean',
  overall_status: 'string',
  checks: 'array',
});

export const frmModuleExtractionReportSchema = objectContractSchema<FrmModuleExtractionReport>({
  source_frm_path: 'string',
  container_format: 'string',
  output_dir: 'string',
  modules: 'array',
});

export const mainPassthroughReportSchema = objectContractSchema<MainPassthroughReport>({
  file_size: 'number',
  expected_size_match: 'boolean',
  detected_mode: 'string',
  sites: 'array',
});

export const mainPassthroughRspPlanSchema: z.ZodType<MainPassthroughRspPlan> = z.object({
  handshake_hex: stringSchema,
  nak_byte_hex: stringSchema,
  serial_state_base_va: stringSchema,
  serial_callback_va: stringSchema,
  isr_ctx_ptr_va: stringSchema,
  isr_saved_pc_offset: stringSchema,
  passthrough_frames: stringListSchema,
  factory_restore_frames: stringListSchema,
  callback_write_frame: stringSchema.nullable(),
  pico_cli_shortcuts: stringListSchema,
});

export const norDumperStubResultSchema: z.ZodType<NorDumperStubResult> = z.object({
  start_addr: stringSchema,
  total_len_bytes: finiteNumberSchema,
  block_size: finiteNumberSchema,
  load_addr: stringSchema,
  raw_stub_bytes: finiteNumberSchema,
  wrapped_digadiag: booleanSchema,
  output_bytes: finiteNumberSchema,
  written_path: stringSchema.nullable(),
  stub_hex: stringSchema,
});

export const bootSequenceReportSchema = objectContractSchema<BootSequenceReport>({
  scenario: 'string',
  inquiry_id: 'string',
  steps: 'array',
  uart_boot_transcript: 'array',
  startup_succeeded: 'boolean',
  unlock_media_verified: 'boolean',
  final_boot_code_hex: 'string',
});

export const matshitaInjectWriteResultSchema = objectContractSchema<MatshitaInjectWriteResult>({
  record: 'object',
  snapshot: 'object',
});

export const serialCliResponseSchema: z.ZodType<SerialCliResponse> = z.object({
  command: stringSchema,
  authorized_flag_cd8: finiteNumberSchema,
  s211_flag_d78: finiteNumberSchema,
  slog_enabled: booleanSchema,
  output_lines: stringListSchema,
  status: stringSchema,
});

export const frmUnlockVerificationSchema: z.ZodType<FrmUnlockVerificationSummary> = z.object({
  container_kind: stringSchema,
  container_bytes: finiteNumberSchema,
  sha256: stringSchema,
  entry_count: finiteNumberSchema,
  bootloader_jump_va_hex: stringSchema,
  extrhead_valid: booleanSchema.nullable(),
  verified: booleanSchema,
  notes: stringListSchema,
});

export const packUnlockFrmResultSchema: z.ZodType<PackUnlockFrmResult> = z.object({
  verification: frmUnlockVerificationSchema,
  output_path: stringSchema.nullable(),
  container_bytes: finiteNumberSchema,
});

export const sdTargetDriveListSchema = arrayContractSchema<SdTargetDriveInfo>({
  device_path: 'string',
  display_name: 'string',
  size_bytes: 'number',
  size_gb: 'number',
  drive_role: 'string',
  bus_type: 'string',
  removable: 'boolean',
  safe_sd_target: 'boolean',
  expected_confirm_token: 'string',
  advisory: 'object',
});

export const sdCardCreatorReportSchema = objectContractSchema<SdCardCreatorReport>({
  target: 'string',
  target_kind: 'string',
  model: 'string',
  volume_mb: 'number',
  cleanroom_only: 'boolean',
  bytes_written: 'number',
  image_sha256: 'string',
  advisory: 'object',
  files: 'array',
  emu_gate: 'object',
  readback_verified: 'boolean',
  inspection: 'object',
  next_steps: 'array',
});
