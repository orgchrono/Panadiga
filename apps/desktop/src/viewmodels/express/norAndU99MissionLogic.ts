/**
 * @file viewmodels/express/norAndU99MissionLogic.ts
 * @brief Pure orchestration helpers for Express U99 PANAMON1 rescue and 8 MiB NOR CoW audit/repair.
 */

import { UPPER_NOR_CONFIRM_TOKEN } from '@/constants';
import { translate } from '@/i18n/useTranslation';
import type {
  Eh55BgoAuditReport,
  NorDumpProgressEvent,
  NorRepairExpressOutcome,
  NvramCleanProgressEvent,
  NvramCleanReport,
  PicoEh55NorDumpResponse,
  PicoPanamon1CleanNvramResponse,
} from '@/models';
import { mintCanonicalOperationNonce, requestLiveBgoNonce } from '@/services/benchStreamService';
import {
  picoEh55BgoAudit,
  picoEh55BgoRepair,
  picoEh55NorDump,
  picoPanamon1CleanNvram,
  subscribeNorDumpProgress,
  subscribeNvramCleanProgress,
} from '@/services/pipelineService';
import { analyzeFlashDump, cleanNvramSurgical } from '@/services/storageCryptoService';
import { emitNvramCleanedEvent } from '@/services/systemService';
import { EXPRESS_PROGRESS_DONE_DEFAULT, type ShowToastFn } from './sdMissionLogic';

export function buildInitialNvramProgress(cleanPort: string): NvramCleanProgressEvent {
  return {
    port: cleanPort,
    stage: 'connect_bridge',
    current: 0,
    total: EXPRESS_PROGRESS_DONE_DEFAULT,
    detail: cleanPort,
  };
}

export function summarizeBgoRepairOutcome(
  bgoRes: Awaited<ReturnType<typeof picoEh55BgoRepair>>,
  targetNor: string | undefined,
  liveUpperNor: boolean,
): NorRepairExpressOutcome {
  return {
    mode: liveUpperNor ? 'bgo_live' : 'bgo_cow',
    summaryPath:
      bgoRes.liveReport?.backup_path ??
      bgoRes.cowOutPath ??
      bgoRes.outPlanPath ??
      targetNor ??
      '',
    sha256: bgoRes.liveReport?.post_bgo_sha256 ?? bgoRes.plan.expected_post_sha256,
  };
}

export async function runU99RescueMission(params: {
  readonly cleanPort: string;
  readonly onProgress: (ev: NvramCleanProgressEvent) => void;
  readonly onReport: (report: PicoPanamon1CleanNvramResponse) => void;
  readonly showToast: ShowToastFn;
}): Promise<void> {
  params.onProgress(buildInitialNvramProgress(params.cleanPort));
  const unlisten = await subscribeNvramCleanProgress(params.onProgress);
  try {
    const cleanPort = params.cleanPort.trim().split(/\s+/)[0] ?? '';
    const nonceId = await mintCanonicalOperationNonce(
      'nor_write',
      'SA134..SA141',
      'panamon1_nvram_clean',
      cleanPort,
    );
    const report = await picoPanamon1CleanNvram({ portName: cleanPort, nonceId });
    params.onReport(report);
    emitNvramCleanedEvent(true);
    params.showToast({
      type: 'success',
      title: translate('errors.nvram.surgicalCleanBadgeTitle'),
      message: translate('errors.pipelines.panamon1CleanDone'),
    });
  } finally {
    unlisten();
  }
}

export async function runLocalNorInspectMission(params: {
  readonly localNorPath?: string;
  readonly onAudit: (nvram: NvramCleanReport, bgo: Eh55BgoAuditReport) => void;
}): Promise<void> {
  const normalizedPath = params.localNorPath?.trim() || undefined;
  const nvram = await analyzeFlashDump(normalizedPath);
  const bgo = await picoEh55BgoAudit({
    sourceMode: 'DUMP_FILE',
    norPath: normalizedPath ?? nvram.input_file,
  });
  params.onAudit(nvram, bgo);
}

export async function runPicoNorInspectMission(params: {
  readonly cleanPort: string;
  readonly onProgress: (ev: NorDumpProgressEvent) => void;
  readonly onDumpReport: (report: PicoEh55NorDumpResponse) => void;
  readonly onAudit: (nvram: NvramCleanReport, bgo: Eh55BgoAuditReport) => void;
  readonly showToast: ShowToastFn;
}): Promise<void> {
  const unlisten = await subscribeNorDumpProgress(params.onProgress);
  try {
    const dumpRes = await picoEh55NorDump({ portName: params.cleanPort, slice: 'full' });
    params.onDumpReport(dumpRes);
    const [nvram, bgo] = await Promise.all([
      analyzeFlashDump(dumpRes.outputPath),
      picoEh55BgoAudit({ sourceMode: 'DUMP_FILE', norPath: dumpRes.outputPath }),
    ]);
    params.onAudit(nvram, bgo);
    params.showToast({ type: 'success', title: translate('errors.pipelines.norDumped') });
  } finally {
    unlisten();
  }
}

function resolveNorRepairTargetPath(params: {
  readonly norSourceMode?: 'local' | 'pico';
  readonly localNorPath?: string;
  readonly norAuditNvram: NvramCleanReport | null;
  readonly norDumpReport: PicoEh55NorDumpResponse | null;
}): string | undefined {
  if (params.norSourceMode === 'pico') {
    return params.norDumpReport?.outputPath || params.norAuditNvram?.input_file;
  }
  const directLocal = params.localNorPath?.trim();
  if (directLocal) return directLocal;
  const auditedFile = params.norAuditNvram?.input_file;
  if (auditedFile && auditedFile !== params.norDumpReport?.outputPath) {
    return auditedFile;
  }
  return undefined;
}

export async function runNorRepairMission(params: {
  readonly liveUpperNor: boolean;
  readonly norSourceMode?: 'local' | 'pico';
  readonly portName: string;
  readonly localNorPath?: string;
  readonly selectedModel?: string;
  readonly norAuditNvram: NvramCleanReport | null;
  readonly norDumpReport: PicoEh55NorDumpResponse | null;
  readonly onNvramUpdated: (report: NvramCleanReport) => void;
  readonly onBgoUpdated: (audit: Eh55BgoAuditReport) => void;
  readonly onResult: (result: NorRepairExpressOutcome) => void;
  readonly showToast: ShowToastFn;
}): Promise<void> {
  const targetNor = resolveNorRepairTargetPath(params);
  if (params.norSourceMode === 'local' && !targetNor) {
    throw new Error(translate('errors.pipelines.localNorRequired'));
  }

  const shouldRunOfflineNvramClean =
    !params.liveUpperNor && (params.norAuditNvram?.nvram_non_ff_bytes ?? 0) > 0;
  if (shouldRunOfflineNvramClean) {
    const cleaned = await cleanNvramSurgical({
      ...(targetNor ? { inputPath: targetNor } : {}),
      ...(params.selectedModel ? { modelId: params.selectedModel } : {}),
    });
    params.onNvramUpdated(cleaned);
    emitNvramCleanedEvent(true);
    params.onResult({
      mode: 'nvram_clean',
      summaryPath: cleaned.output_file,
      sha256: cleaned.clean_sha256,
    });
    params.showToast({
      type: 'success',
      title: translate('errors.nvram.surgicalCleanTitle'),
      message: translate('errors.nvram.surgicalCleanMsg'),
    });
    return;
  }

  const trimmedPort = params.portName.trim();
  if (params.liveUpperNor && !trimmedPort) {
    throw new Error(translate('errors.pipelines.nvramPortRequired'));
  }

  const liveNonce = params.liveUpperNor ? await requestLiveBgoNonce(targetNor) : null;
  const bgoRes = await picoEh55BgoRepair({
    norPath: targetNor,
    dryRunOnly: !params.liveUpperNor,
    ...(params.liveUpperNor
      ? {
          portName: trimmedPort,
          confirmToken: UPPER_NOR_CONFIRM_TOKEN,
          ...(liveNonce ? { nonceId: liveNonce.nonce_id } : {}),
        }
      : {}),
  });
  params.onBgoUpdated(bgoRes.plan.post_audit);
  params.onResult(summarizeBgoRepairOutcome(bgoRes, targetNor, params.liveUpperNor));
  params.showToast({
    type: 'success',
    title: translate(
      params.liveUpperNor ? 'errors.pipelines.bgoLiveApplied' : 'errors.pipelines.bgoDryRunReady',
    ),
  });
}
