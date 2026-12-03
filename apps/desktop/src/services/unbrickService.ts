/**
 * @file services/unbrickService.ts
 * @brief Domain RPC wrapper for Pre-MAIN Unbrick workbench, SD kit builder, TBC passthrough, & Matshita emulator.
 */

import type {
  BootSequenceReport,
  FlashSdRecoveryCardRequest,
  FrmModuleExtractionReport,
  FrmUnlockVerificationSummary,
  MainPassthroughReport,
  MainPassthroughRspPlan,
  MatshitaBootScenario,
  MatshitaInjectWriteResult,
  NorDumperStubResult,
  PackUnlockFrmResult,
  SdCardCreatorReport,
  SdDiskInspectionReport,
  SdFlashProgressEvent,
  SdMediaVerificationReport,
  SdTargetDriveInfo,
  SdUnbrickKitReport,
  SdUnbrickKitRequestDto,
  SerialCliResponse,
  UnbrickWorkspaceReport,
} from '@/models';
import { invokeCommandValidated, listenEvent } from './ipc';
import {
  bootSequenceReportSchema,
  frmModuleExtractionReportSchema,
  frmUnlockVerificationSchema,
  mainPassthroughReportSchema,
  mainPassthroughRspPlanSchema,
  matshitaInjectWriteResultSchema,
  norDumperStubResultSchema,
  packUnlockFrmResultSchema,
  sdCardCreatorReportSchema,
  sdDiskInspectionReportSchema,
  sdMediaVerificationSchema,
  sdTargetDriveListSchema,
  sdUnbrickKitReportSchema,
  serialCliResponseSchema,
  unbrickWorkspaceReportSchema,
} from './ipcSchemas';

export const inspectUnbrickWorkbench = (
  args?: Record<string, unknown>,
): Promise<UnbrickWorkspaceReport> =>
  invokeCommandValidated<UnbrickWorkspaceReport>(
    'inspect_unbrick_workbench',
    unbrickWorkspaceReportSchema,
    args,
  );

export const prepareSdUnbrickKit = (request: SdUnbrickKitRequestDto): Promise<SdUnbrickKitReport> =>
  invokeCommandValidated<SdUnbrickKitReport>(
    'prepare_sd_unbrick_kit_command',
    sdUnbrickKitReportSchema,
    { request },
  );

export const verifySdUnbrickMedia = (sdRootDir: string): Promise<SdMediaVerificationReport> =>
  invokeCommandValidated<SdMediaVerificationReport>(
    'verify_sd_unbrick_media_command',
    sdMediaVerificationSchema,
    { sdRootDir },
  );

export const inspectSdDisk = (target: string): Promise<SdDiskInspectionReport> =>
  invokeCommandValidated<SdDiskInspectionReport>(
    'inspect_sd_disk_command',
    sdDiskInspectionReportSchema,
    { target },
  );

export const extractFrmModules = (params: {
  frmPath: string;
  outDir: string;
  unpackPayloads: boolean;
}): Promise<FrmModuleExtractionReport> =>
  invokeCommandValidated<FrmModuleExtractionReport>(
    'extract_frm_modules_command',
    frmModuleExtractionReportSchema,
    {
      frmPath: params.frmPath,
      outDir: params.outDir,
      unpackPayloads: params.unpackPayloads,
    },
  );

export const patchMainPassthrough = (params: {
  action: 'inspect' | 'patch';
  inputPath: string;
  outPath?: string;
  mode: string;
}): Promise<MainPassthroughReport> =>
  invokeCommandValidated<MainPassthroughReport>(
    'patch_main_passthrough_command',
    mainPassthroughReportSchema,
    {
      action: params.action,
      inputPath: params.inputPath,
      outPath: params.outPath,
      mode: params.mode,
    },
  );

export const generateMainRspPlan = (callbackTargetVa?: string): Promise<MainPassthroughRspPlan> =>
  invokeCommandValidated<MainPassthroughRspPlan>(
    'patch_main_passthrough_command',
    mainPassthroughRspPlanSchema,
    {
      action: 'rsp_plan',
      callbackTargetVa,
    },
  );

export const buildNorDumperStub = (params: {
  startAddr: string;
  totalLen: string;
  blockSize: number;
  loadAddr: string;
  outPath?: string;
  wrapAsDigadiag: boolean;
}): Promise<NorDumperStubResult> =>
  invokeCommandValidated<NorDumperStubResult>(
    'build_nor_dumper_stub_command',
    norDumperStubResultSchema,
    {
      startAddr: params.startAddr,
      totalLen: params.totalLen,
      blockSize: params.blockSize,
      loadAddr: params.loadAddr,
      outPath: params.outPath,
      wrapAsDigadiag: params.wrapAsDigadiag,
    },
  );

export const runMatshitaBootEmu = (scenario: MatshitaBootScenario): Promise<BootSequenceReport> =>
  invokeCommandValidated<BootSequenceReport>('run_matshita_boot_emu', bootSequenceReportSchema, {
    scenario,
  });

export const injectMatshitaAtapiWrite = (params: {
  targetVa?: string;
  offset: number;
  mode: number;
  useVendorEd: boolean;
  payloadHex: string;
}): Promise<MatshitaInjectWriteResult> =>
  invokeCommandValidated<MatshitaInjectWriteResult>(
    'inject_matshita_atapi_write',
    matshitaInjectWriteResultSchema,
    params,
  );

export const runMatshitaSerialCmd = (command: string, unlockPass: boolean): Promise<SerialCliResponse> =>
  invokeCommandValidated<SerialCliResponse>('run_matshita_serial_cmd', serialCliResponseSchema, {
    command,
    unlockPass,
  });

export const verifyFrmUnlockContainer = (
  containerKind: string,
  frmPath: string,
): Promise<FrmUnlockVerificationSummary> =>
  invokeCommandValidated<FrmUnlockVerificationSummary>(
    'verify_frm_unlock_command',
    frmUnlockVerificationSchema,
    {
      containerKind,
      frmPath,
    },
  );

export const packFrmUnlockContainer = (params: {
  containerKind: string;
  outPath?: string;
  payloadHex?: string;
}): Promise<PackUnlockFrmResult> =>
  invokeCommandValidated<PackUnlockFrmResult>(
    'pack_unlock_frm_command',
    packUnlockFrmResultSchema,
    params,
  );

export const inspectSdCardTargets = (): Promise<SdTargetDriveInfo[]> =>
  invokeCommandValidated<SdTargetDriveInfo[]>(
    'inspect_sd_card_targets_command',
    sdTargetDriveListSchema,
  );

export const flashSdRecoveryCard = (
  request: FlashSdRecoveryCardRequest,
): Promise<SdCardCreatorReport> =>
  invokeCommandValidated<SdCardCreatorReport>(
    'flash_sd_recovery_card_command',
    sdCardCreatorReportSchema,
    { request },
  );

export const subscribeSdFlashProgress = (
  handler: (payload: SdFlashProgressEvent) => void,
): Promise<() => void> => listenEvent('sd://flash-progress', handler);
