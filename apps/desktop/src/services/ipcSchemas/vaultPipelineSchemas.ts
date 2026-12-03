import { z } from 'zod';
import type {
  ApplyMainTbcBypassesResponse,
  ApplyRegionCalibrationResponse,
  ComposedHddFlashReport,
  DvdCreatorReport,
  Eh55BgoAuditReport,
  Eh55HddFlashReport,
  HardenSdUnbrickKitResponse,
  NorFingerprintReport,
  OpticalBurnerDriveInfo,
  PicoEh55BgoRepairResponse,
  PicoEh55NorDumpResponse,
  PicoPanamon1CleanNvramResponse,
  PicoProbeDavisIdeResponse,
  ProfileAuthorizationOutcome,
  RegistryValidationReport,
  ResolvedModelProfile,
  SafeTargetDiskInfo,
  TvCalibrationBundleReport,
  VaultArtifactRecord,
  VaultSessionManifest,
} from '@/models';
import {
  arrayContractSchema,
  booleanSchema,
  finiteNumberSchema,
  objectContractSchema,
  stringListSchema,
  stringSchema,
} from './helpers';

export const vaultArtifactRecordSchema = objectContractSchema<VaultArtifactRecord>({
  id: 'string',
  bucket: 'string',
  filename: 'string',
  relativePath: 'string',
  sizeBytes: 'number',
  sha256: 'string',
  origin: 'string',
  createdAtEpochS: 'number',
  emuVerified: 'boolean',
});

const vaultSessionFields = {
  sessionId: 'string',
  modelId: 'string',
  loaderProfile: 'string',
  createdAtEpochS: 'number',
  sessionDir: 'string',
  completedSteps: 'array',
  currentStep: 'string',
  rawArtifacts: 'array',
  frmArtifacts: 'array',
  recompiledArtifacts: 'array',
} as const;

export const vaultSessionManifestSchema = objectContractSchema<VaultSessionManifest>(vaultSessionFields);
export const vaultSessionManifestListSchema = arrayContractSchema<VaultSessionManifest>(vaultSessionFields);

export const composedHddFlashReportSchema = objectContractSchema<ComposedHddFlashReport>({
  devicePath: 'string',
  diskBytes: 'number',
  totalSectors: 'number',
  busTypeId: 'number',
  mirrorMainLba: 'number',
  backupBinPath: 'string',
  backupManifestPath: 'string',
  backup64kSha256: 'string',
  layoutSha256: 'string',
  p1MainBytesWritten: 'number',
  p2DrvBytesWritten: 'number',
  mirrorMainBytesWritten: 'number',
  emuGate: 'object',
  readbackVerified: 'boolean',
});

export const opticalBurnerDriveListSchema = arrayContractSchema<OpticalBurnerDriveInfo>({
  deviceId: 'string',
  displayName: 'string',
  osBackend: 'string',
  supportedWriteSpeedsKbps: 'array',
  minWriteSpeedKbps: 'number',
  minWriteSpeedLabel: 'string',
  safeOpticalTarget: 'boolean',
  expectedConfirmToken: 'string',
});

export const dvdCreatorReportSchema = objectContractSchema<DvdCreatorReport>({
  target: 'string',
  targetKind: 'string',
  model: 'string',
  volumeLabel: 'string',
  cleanroomOnly: 'boolean',
  bytesWritten: 'number',
  isoSha256: 'string',
  writeSpeedPolicy: 'string',
  files: 'array',
  emuGate: 'object',
  inspection: 'object',
  nextSteps: 'array',
});

const resolvedModelProfileFields = {
  manifest: 'object',
  board: 'nullableObject',
  socCore: 'nullableObject',
  soc: 'nullableObject',
  flashChip: 'nullableObject',
  eepromChips: 'array',
  firmwareTrain: 'nullableObject',
  norLayout: 'nullableObject',
  mediaFormats: 'array',
  effectiveCapabilities: 'object',
} as const;

export const resolvedModelProfileSchema = objectContractSchema<ResolvedModelProfile>(
  resolvedModelProfileFields,
);
export const resolvedModelProfileListSchema = arrayContractSchema<ResolvedModelProfile>(
  resolvedModelProfileFields,
);

export const registryValidationReportSchema: z.ZodType<RegistryValidationReport> = z.object({
  valid: booleanSchema,
  socCoreCount: finiteNumberSchema,
  socCount: finiteNumberSchema,
  flashChipCount: finiteNumberSchema,
  eepromChipCount: finiteNumberSchema,
  firmwareTrainCount: finiteNumberSchema,
  norLayoutCount: finiteNumberSchema,
  mediaFormatCount: finiteNumberSchema,
  boardCount: finiteNumberSchema,
  modelCount: finiteNumberSchema,
  checksRun: finiteNumberSchema,
  checksFailed: finiteNumberSchema,
  safetyChecksPassed: finiteNumberSchema,
  errors: stringListSchema,
});

const authDecisionSchema = objectContractSchema<{ modelId: string }>({
  modelId: 'string',
  capability: 'string',
});

export const profileAuthorizationOutcomeSchema: z.ZodType<ProfileAuthorizationOutcome> =
  objectContractSchema<ProfileAuthorizationOutcome>({ allowed: 'boolean' }).refine(
    (outcome) =>
      (outcome.authorization === null || authDecisionSchema.safeParse(outcome.authorization).success) &&
      (outcome.denial === null || authDecisionSchema.safeParse(outcome.denial).success),
    { message: 'INVALID_AUTHORIZATION_OUTCOME' },
  );

export const norFingerprintReportSchema = objectContractSchema<NorFingerprintReport>({
  detectedModel: 'string',
  displayLabel: 'string',
  isSizeOnly: 'boolean',
  matchedProbe: 'string',
  hasEemulF1Marker: 'boolean',
  dumpSizeBytes: 'number',
  candidates: 'array',
});

export const tvCalibrationBundleSchema = objectContractSchema<TvCalibrationBundleReport>({
  profile: 'object',
  metadata_and_dev_oem_only: 'boolean',
  warnings: 'array',
});

export const applyRegionCalibrationSchema = objectContractSchema<ApplyRegionCalibrationResponse>({
  outputDir: 'string',
  metadataAndDevOemOnly: 'boolean',
  bundleAudit: 'object',
});

export const hardenSdUnbrickKitSchema = objectContractSchema<HardenSdUnbrickKitResponse>({
  kitReport: 'object',
  hardenedVerification: 'object',
  factoryProg061Blocked: 'boolean',
});

export const applyMainTbcBypassesSchema = objectContractSchema<ApplyMainTbcBypassesResponse>({
  appliancePlan: 'object',
});

export const safeTargetDiskListSchema = arrayContractSchema<SafeTargetDiskInfo>({
  device_path: 'string',
  display_name: 'string',
  size_bytes: 'number',
  size_gb: 'number',
  bus_type: 'string',
  bus_type_id: 'number',
  is_nvme_blocked: 'boolean',
  is_os_blocked: 'boolean',
  safe_to_flash: 'boolean',
});

export const eh55HddFlashReportSchema: z.ZodType<Eh55HddFlashReport> = z.object({
  device_path: stringSchema,
  disk_bytes: finiteNumberSchema,
  bus_type_id: finiteNumberSchema,
  mirror_main_lba: finiteNumberSchema,
  backup_bin_path: stringSchema,
  backup_manifest_path: stringSchema,
  backup_64k_sha256: stringSchema,
  primary_bytes_written: finiteNumberSchema,
  primary_sha256: stringSchema,
  mirror_bytes_written: finiteNumberSchema,
  mirror_sha256: stringSchema.nullable(),
  readback_verified: booleanSchema,
});

export const picoEh55NorDumpResponseSchema = objectContractSchema<PicoEh55NorDumpResponse>({
  outputPath: 'string',
  startVaHex: 'string',
  totalLen: 'number',
  sha256: 'string',
  slices: 'array',
});

export const eh55BgoAuditReportSchema = objectContractSchema<Eh55BgoAuditReport>({
  healthy: 'boolean',
  total_sectors: 'number',
  p1_active_count: 'number',
  p1_migrating_count: 'number',
  p2_present_ids: 'array',
  p2_missing_ids: 'array',
  spare_sas: 'array',
  corrupt_sas: 'array',
  active_l2p_pages: 'number',
  l2p_tag_mismatches: 'number',
  fat_mirror_mismatches: 'number',
  nfrom_file_count: 'number',
  sectors: 'array',
});

export const picoEh55BgoRepairResponseSchema = objectContractSchema<PicoEh55BgoRepairResponse>({
  dryRunOnly: 'boolean',
  sa0ToSa3LockedE05: 'boolean',
  plan: 'object',
});

export const picoProbeDavisIdeResponseSchema = objectContractSchema<PicoProbeDavisIdeResponse>({
  port: 'string',
  driveSelHex: 'string',
  lethal0xc000100cBlocked: 'boolean',
  report: 'object',
});

export const picoPanamon1CleanNvramSchema = objectContractSchema<PicoPanamon1CleanNvramResponse>({
  backupPath: 'string',
  sha256Before: 'string',
  sha256After: 'string',
  erasedSectors: 'number',
  verifiedAllFf: 'boolean',
  bytesErased: 'number',
  nextStep: 'string',
});
