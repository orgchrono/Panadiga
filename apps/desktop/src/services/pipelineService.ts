/**
 * @file services/pipelineService.ts
 * @brief Typed Tauri IPC wrappers & reactive streaming listeners for workbench recovery pipelines.
 */

import type {
  ApplyMainTbcBypassesRequest,
  ApplyMainTbcBypassesResponse,
  ApplyRegionCalibrationRequest,
  ApplyRegionCalibrationResponse,
  BgoRepairProgressEvent,
  Eh55BgoAuditReport,
  Eh55HddFlashReport,
  FlashEh55HddSafeRequest,
  HardenSdUnbrickKitRequest,
  HardenSdUnbrickKitResponse,
  HddFlashProgressEvent,
  InspectRegionCalibrationRequest,
  NorDumpProgressEvent,
  NvramCleanProgressEvent,
  PicoEh55BgoAuditRequest,
  PicoEh55BgoRepairRequest,
  PicoEh55BgoRepairResponse,
  PicoEh55NorDumpRequest,
  PicoEh55NorDumpResponse,
  PicoPanamon1CleanNvramRequest,
  PicoPanamon1CleanNvramResponse,
  PicoProbeDavisIdeRequest,
  PicoProbeDavisIdeResponse,
  SafeTargetDiskInfo,
  TvCalibrationBundleReport,
} from '@/models';
import { invokeCommandValidated, listenEvent } from './ipc';
import {
  applyMainTbcBypassesSchema,
  applyRegionCalibrationSchema,
  eh55BgoAuditReportSchema,
  eh55HddFlashReportSchema,
  hardenSdUnbrickKitSchema,
  picoEh55BgoRepairResponseSchema,
  picoEh55NorDumpResponseSchema,
  picoPanamon1CleanNvramSchema,
  picoProbeDavisIdeResponseSchema,
  safeTargetDiskListSchema,
  tvCalibrationBundleSchema,
} from './ipcSchemas';

export const inspectRegionCalibration = (
  request: InspectRegionCalibrationRequest,
): Promise<TvCalibrationBundleReport> =>
  invokeCommandValidated<TvCalibrationBundleReport>(
    'inspect_region_calibration_command',
    tvCalibrationBundleSchema,
    { request },
  );

export const applyRegionCalibration = (
  request: ApplyRegionCalibrationRequest,
): Promise<ApplyRegionCalibrationResponse> =>
  invokeCommandValidated<ApplyRegionCalibrationResponse>(
    'apply_region_calibration_command',
    applyRegionCalibrationSchema,
    { request },
  );

export const hardenSdUnbrickKit = (
  request: HardenSdUnbrickKitRequest,
): Promise<HardenSdUnbrickKitResponse> =>
  invokeCommandValidated<HardenSdUnbrickKitResponse>(
    'harden_sd_unbrick_kit_command',
    hardenSdUnbrickKitSchema,
    { request },
  );

export const applyMainTbcBypasses = (
  request: ApplyMainTbcBypassesRequest,
): Promise<ApplyMainTbcBypassesResponse> =>
  invokeCommandValidated<ApplyMainTbcBypassesResponse>(
    'apply_main_tbc_bypasses_command',
    applyMainTbcBypassesSchema,
    { request },
  );

export const inspectSafeTargetDisks = (): Promise<SafeTargetDiskInfo[]> =>
  invokeCommandValidated<SafeTargetDiskInfo[]>(
    'inspect_safe_target_disks_command',
    safeTargetDiskListSchema,
  );

export const flashEh55HddSafe = (
  request: FlashEh55HddSafeRequest,
): Promise<Eh55HddFlashReport> =>
  invokeCommandValidated<Eh55HddFlashReport>(
    'flash_eh55_hdd_safe_command',
    eh55HddFlashReportSchema,
    { request },
  );

export const picoEh55NorDump = (
  request: PicoEh55NorDumpRequest,
): Promise<PicoEh55NorDumpResponse> =>
  invokeCommandValidated<PicoEh55NorDumpResponse>(
    'pico_eh55_nor_dump_command',
    picoEh55NorDumpResponseSchema,
    { request },
  );

export const picoEh55BgoAudit = (
  request: PicoEh55BgoAuditRequest,
): Promise<Eh55BgoAuditReport> =>
  invokeCommandValidated<Eh55BgoAuditReport>(
    'pico_eh55_bgo_audit_command',
    eh55BgoAuditReportSchema,
    { request },
  );

export const picoEh55BgoRepair = (
  request: PicoEh55BgoRepairRequest,
): Promise<PicoEh55BgoRepairResponse> =>
  invokeCommandValidated<PicoEh55BgoRepairResponse>(
    'pico_eh55_bgo_repair_command',
    picoEh55BgoRepairResponseSchema,
    { request },
  );

export const picoProbeDavisIde = (
  request: PicoProbeDavisIdeRequest,
): Promise<PicoProbeDavisIdeResponse> =>
  invokeCommandValidated<PicoProbeDavisIdeResponse>(
    'pico_probe_davis_ide_command',
    picoProbeDavisIdeResponseSchema,
    { request },
  );

export const picoPanamon1CleanNvram = (
  request: PicoPanamon1CleanNvramRequest,
): Promise<PicoPanamon1CleanNvramResponse> =>
  invokeCommandValidated<PicoPanamon1CleanNvramResponse>(
    'pico_panamon1_clean_nvram_command',
    picoPanamon1CleanNvramSchema,
    { request },
  );

export const subscribeHddFlashProgress = (
  handler: (payload: HddFlashProgressEvent) => void,
): Promise<() => void> => listenEvent('hdd://flash-progress', handler);

export const subscribeNorDumpProgress = (
  handler: (payload: NorDumpProgressEvent) => void,
): Promise<() => void> => listenEvent('nor://dump-progress', handler);

export const subscribeNvramCleanProgress = (
  handler: (payload: NvramCleanProgressEvent) => void,
): Promise<() => void> => listenEvent('nvram://clean-progress', handler);

export const subscribeBgoRepairProgress = (
  handler: (payload: BgoRepairProgressEvent) => void,
): Promise<() => void> => listenEvent('bgo://repair-progress', handler);

export const subscribeDavisProbeResult = (
  handler: (payload: PicoProbeDavisIdeResponse) => void,
): Promise<() => void> => listenEvent('davis://probe-result', handler);
