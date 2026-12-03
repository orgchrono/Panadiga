/**
 * @file services/vaultService.ts
 * @brief Typed Tauri IPC wrappers for Segregated Forensic Vaults, Mandatory Mn103Vm Gate,
 *        Optical ISO 9660 (1x) DVD Creator, Streaming Composed HDD Flash, and Relational Hardware Profiles.
 */

import type {
  Capability,
  ComposedHddFlashReport,
  CreateDvdRecoveryDiscRequest,
  DvdBurnProgressEvent,
  DvdCreatorReport,
  FlashComposedHddSafeRequest,
  LabOverride,
  NorFingerprintReport,
  OpticalBurnerDriveInfo,
  PreWriteGateReport,
  ProfileAuthorizationOutcome,
  RegistryValidationReport,
  ResolvedModelProfile,
  RunPreWriteEmuGateRequest,
  RuntimeFingerprint,
  StrictWorkflowStep,
  VaultArtifactRecord,
  VaultIngestFileRequest,
  VaultInitSessionRequest,
  VaultSessionManifest,
} from '@/models';
import { invokeCommandValidated, listenEvent } from './ipc';
import {
  composedHddFlashReportSchema,
  dvdCreatorReportSchema,
  norFingerprintReportSchema,
  opticalBurnerDriveListSchema,
  preWriteGateSchema,
  profileAuthorizationOutcomeSchema,
  registryValidationReportSchema,
  resolvedModelProfileListSchema,
  resolvedModelProfileSchema,
  vaultArtifactRecordSchema,
  vaultSessionManifestListSchema,
  vaultSessionManifestSchema,
} from './ipcSchemas';

export const initVaultSession = (
  request: VaultInitSessionRequest,
): Promise<VaultSessionManifest> =>
  invokeCommandValidated<VaultSessionManifest>(
    'vault_init_session_command',
    vaultSessionManifestSchema,
    { request },
  );

export const listVaultSessions = (): Promise<VaultSessionManifest[]> =>
  invokeCommandValidated<VaultSessionManifest[]>(
    'vault_list_sessions_command',
    vaultSessionManifestListSchema,
  );

export const getVaultSession = (sessionId: string): Promise<VaultSessionManifest> =>
  invokeCommandValidated<VaultSessionManifest>(
    'vault_get_session_command',
    vaultSessionManifestSchema,
    { sessionId },
  );

export const ingestVaultFile = (
  request: VaultIngestFileRequest,
): Promise<VaultArtifactRecord> =>
  invokeCommandValidated<VaultArtifactRecord>(
    'vault_ingest_file_command',
    vaultArtifactRecordSchema,
    { request },
  );

export const markVaultWorkflowStep = (
  sessionId: string,
  step: StrictWorkflowStep,
): Promise<VaultSessionManifest> =>
  invokeCommandValidated<VaultSessionManifest>(
    'vault_mark_step_command',
    vaultSessionManifestSchema,
    { sessionId, step },
  );

export const runPreWriteEmuGate = (
  request: RunPreWriteEmuGateRequest,
): Promise<PreWriteGateReport> =>
  invokeCommandValidated<PreWriteGateReport>(
    'vault_run_prewrite_emu_gate_command',
    preWriteGateSchema,
    { request },
  );

export const flashComposedHddSafe = (
  request: FlashComposedHddSafeRequest,
): Promise<ComposedHddFlashReport> =>
  invokeCommandValidated<ComposedHddFlashReport>(
    'flash_composed_hdd_safe_command',
    composedHddFlashReportSchema,
    { request },
  );

export const inspectOpticalBurners = (): Promise<OpticalBurnerDriveInfo[]> =>
  invokeCommandValidated<OpticalBurnerDriveInfo[]>(
    'inspect_optical_burners_command',
    opticalBurnerDriveListSchema,
  );

export const createDvdRecoveryDisc = (
  request: CreateDvdRecoveryDiscRequest,
): Promise<DvdCreatorReport> =>
  invokeCommandValidated<DvdCreatorReport>(
    'create_dvd_recovery_disc_command',
    dvdCreatorReportSchema,
    { request },
  );

export const subscribeDvdBurnProgress = (
  handler: (payload: DvdBurnProgressEvent) => void,
): Promise<() => void> => listenEvent('dvd://burn-progress', handler);

export const listHardwareProfiles = (): Promise<ResolvedModelProfile[]> =>
  invokeCommandValidated<ResolvedModelProfile[]>(
    'list_hardware_profiles_command',
    resolvedModelProfileListSchema,
  );

export const getResolvedModelProfile = (modelId: string): Promise<ResolvedModelProfile> =>
  invokeCommandValidated<ResolvedModelProfile>(
    'get_resolved_model_profile_command',
    resolvedModelProfileSchema,
    { modelId },
  );

export const validateHardwareProfiles = (): Promise<RegistryValidationReport> =>
  invokeCommandValidated<RegistryValidationReport>(
    'validate_hardware_profiles_command',
    registryValidationReportSchema,
  );

export const authorizeProfileCapability = (
  modelId: string,
  capability: Capability,
  fingerprint?: RuntimeFingerprint,
  labOverride?: LabOverride,
): Promise<ProfileAuthorizationOutcome> =>
  invokeCommandValidated<ProfileAuthorizationOutcome>(
    'authorize_profile_capability_command',
    profileAuthorizationOutcomeSchema,
    {
      modelId,
      capability,
      fingerprint: fingerprint ?? null,
      labOverride: labOverride ?? null,
    },
  );

export const fingerprintNorDump = (filePath: string): Promise<NorFingerprintReport> =>
  invokeCommandValidated<NorFingerprintReport>(
    'fingerprint_nor_dump_command',
    norFingerprintReportSchema,
    { filePath },
  );
