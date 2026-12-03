/**
 * @file services/storageCryptoService.ts
 * @brief Domain RPC client for NVRAM surgery, MEIHFS HDD forensics, physical writer, and FRM crypto.
 */

import { AM34_NVRAM_BASE_ADDR } from '@/constants';
import type {
  CodebookReport,
  CryptanalysisReport,
  DriveWriteReport,
  ExtrheadUnpackReport,
  FrmPackReport,
  FrmTocDumpReport,
  HddAnalysisReport,
  LiveNvramCaptureEvent,
  MainCapacityInspectionReport,
  MainCapacityPatchReport,
  MeihdfsAllocationReport,
  NvramCleanReport,
  PackFrmRequest,
  PartitionExtractionManifest,
  PhysicalDriveInfo,
} from '@/models';
import { getGlobalLocale, translate } from '@/i18n/useTranslation';
import { formatHex32 } from '@/utils/formatters';
import { parseP7501DumpBytes } from './diagnosticParser';
import { invokeCommandValidated } from './ipc';
import {
  codebookReportSchema,
  cryptanalysisReportSchema,
  driveWriteReportSchema,
  extrheadUnpackReportSchema,
  frmPackReportSchema,
  frmTocDumpReportSchema,
  hddAnalysisReportSchema,
  mainCapacityInspectionSchema,
  mainCapacityPatchSchema,
  meihdfsAllocationReportSchema,
  nvramCleanReportSchema,
  partitionExtractionManifestSchema,
  physicalDriveListSchema,
  stringListSchema,
} from './ipcSchemas';

export const analyzeFlashDump = (inputPath?: string): Promise<NvramCleanReport> => {
  const trimmed = inputPath?.trim();
  return trimmed
    ? invokeCommandValidated<NvramCleanReport>('analyze_flash_dump', nvramCleanReportSchema, {
        inputPath: trimmed,
      })
    : invokeCommandValidated<NvramCleanReport>('analyze_flash_dump', nvramCleanReportSchema);
};

export interface CleanNvramSurgicalParams {
  readonly inputPath?: string;
  readonly outputPath?: string;
  readonly modelId?: string;
}

export const cleanNvramSurgical = (
  params?: CleanNvramSurgicalParams,
): Promise<NvramCleanReport> => {
  const inputPath = params?.inputPath?.trim();
  const outputPath = params?.outputPath?.trim();
  const modelId = params?.modelId?.trim();
  const args: Record<string, unknown> = {
    ...(inputPath ? { inputPath } : {}),
    ...(outputPath ? { outputPath } : {}),
    ...(modelId ? { modelId } : {}),
  };
  return Object.keys(args).length > 0
    ? invokeCommandValidated<NvramCleanReport>('clean_nvram', nvramCleanReportSchema, args)
    : invokeCommandValidated<NvramCleanReport>('clean_nvram', nvramCleanReportSchema);
};

export const patchNvramOffset = (params: {
  inputPath: string;
  outputPath: string;
  nvramOffset: number;
  patchHex: string;
}): Promise<NvramCleanReport> =>
  invokeCommandValidated<NvramCleanReport>('patch_nvram_command', nvramCleanReportSchema, params);

/** Decodes P7501 DUMP output into a typed live capture event without touching Redux store directly. */
export async function analyzeLiveNvramDump(
  rawOutput: string,
  source: string,
  port: string,
  baseAddressOverride?: number,
): Promise<LiveNvramCaptureEvent | null> {
  const { baseAddress, bytes } = parseP7501DumpBytes(rawOutput);
  if (bytes.length === 0) return null;

  const effectiveBase = baseAddressOverride ?? baseAddress ?? AM34_NVRAM_BASE_ADDR;
  const baseHex = formatHex32(effectiveBase);
  const report = await invokeCommandValidated<NvramCleanReport>(
    'analyze_live_nvram_bytes',
    nvramCleanReportSchema,
    {
      bytes,
      baseBusAddress: effectiveBase,
      sourceLabel: translate('errors.nvram.livePicoSource', { source, port, addr: baseHex }),
    },
  );

  return {
    source,
    port,
    base_bus_address: baseHex,
    captured_bytes: bytes.length,
    captured_at: new Date().toLocaleTimeString(getGlobalLocale(), { hour12: false }),
    report,
  };
}

export async function inspectHddImage(imagePath?: string): Promise<{
  report: HddAnalysisReport;
  allocReport: MeihdfsAllocationReport;
}> {
  const trimmed = imagePath?.trim();
  const args = trimmed ? { imagePath: trimmed } : {};
  const [report, allocReport] = await Promise.all([
    invokeCommandValidated<HddAnalysisReport>('inspect_hdd', hddAnalysisReportSchema, args),
    invokeCommandValidated<MeihdfsAllocationReport>(
      'decode_meihdfs_allocations',
      meihdfsAllocationReportSchema,
      args,
    ),
  ]);
  return { report, allocReport };
}

export const extractHddPartitions = (imagePath?: string): Promise<PartitionExtractionManifest> =>
  invokeCommandValidated<PartitionExtractionManifest>(
    'extract_partitions',
    partitionExtractionManifestSchema,
    imagePath?.trim() ? { imagePath: imagePath.trim() } : {},
  );

export const inspectHddCapacity = (inputPath?: string): Promise<MainCapacityInspectionReport> => {
  const clean = inputPath?.trim();
  return invokeCommandValidated<MainCapacityInspectionReport>(
    'inspect_hdd_capacity_patch',
    mainCapacityInspectionSchema,
    clean ? { inputPath: clean } : {},
  );
};

export const patchHddCapacity = (params: Record<string, unknown>): Promise<MainCapacityPatchReport> =>
  invokeCommandValidated<MainCapacityPatchReport>(
    'apply_hdd_capacity_patch',
    mainCapacityPatchSchema,
    params,
  );

export const listPhysicalDrives = (role?: string): Promise<PhysicalDriveInfo[]> =>
  invokeCommandValidated<PhysicalDriveInfo[]>(
    'list_physical_drives',
    physicalDriveListSchema,
    role ? { role } : undefined,
  );

export const listHddDrives = (): Promise<PhysicalDriveInfo[]> =>
  invokeCommandValidated<PhysicalDriveInfo[]>('list_hdd_drives', physicalDriveListSchema);

export const listSdCardDrives = (): Promise<PhysicalDriveInfo[]> =>
  invokeCommandValidated<PhysicalDriveInfo[]>('list_sd_card_drives', physicalDriveListSchema);

export const unmountPhysicalDrive = (devicePath: string, nonceId?: string): Promise<string[]> =>
  invokeCommandValidated<string[]>('unmount_physical_drive', stringListSchema, {
    devicePath,
    ...(nonceId ? { nonceId } : {}),
  });

type HddWriteCmd = 'format_hdd_meihdfs' | 'write_hdd_image' | 'restore_hdd_mirrors';

export const executeDiskWriteCommand = (
  cmd: HddWriteCmd,
  args: Record<string, unknown>,
  nonceId?: string,
): Promise<DriveWriteReport> =>
  invokeCommandValidated<DriveWriteReport>(cmd, driveWriteReportSchema, {
    ...args,
    ...(nonceId ? { nonceId } : {}),
  });

export const analyzeFrmBundle = (frmPath: string) => {
  const trimmedPath = frmPath.trim();
  const frmArgs = trimmedPath ? { frmPath: trimmedPath } : undefined;
  return Promise.allSettled([
    invokeCommandValidated<CryptanalysisReport>('analyze_frm', cryptanalysisReportSchema, frmArgs),
    invokeCommandValidated<FrmTocDumpReport>('dump_frm_toc', frmTocDumpReportSchema, frmArgs),
    invokeCommandValidated<CodebookReport>('get_codebook', codebookReportSchema, frmArgs),
  ]);
};

export const listFrmContainers = (): Promise<string[]> =>
  invokeCommandValidated<string[]>('list_frm_containers_command', stringListSchema);

export const packFrmContainer = (request: PackFrmRequest): Promise<FrmPackReport> =>
  invokeCommandValidated<FrmPackReport>('pack_frm_command', frmPackReportSchema, { request });

export const unpackExtrheadPayload = (params: {
  inputPath: string;
  mode: 'auto' | 'main' | 'drv' | 'plain';
  outPath?: string;
}): Promise<ExtrheadUnpackReport> =>
  invokeCommandValidated<ExtrheadUnpackReport>('unpack_extrhead_command', extrheadUnpackReportSchema, {
    inputPath: params.inputPath,
    mode: params.mode,
    outPath: params.outPath || undefined,
  });
