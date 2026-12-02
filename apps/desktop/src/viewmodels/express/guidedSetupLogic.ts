/**
 * @file viewmodels/express/guidedSetupLogic.ts
 * @brief Pure orchestration helpers for Express Guided Setup (PAL-M/NTSC/VHS TBC & Replacement HDD up to 2 TB).
 */

import {
  HDD_CONFIRM_TOKEN_PREFIX,
  TBC_BYPASS_CONFIRM_TOKEN,
  type LbsRegionPresetSlug,
  type TvStandardSlug,
} from '@/constants';
import { translate } from '@/i18n/useTranslation';
import type {
  ApplyMainTbcBypassesResponse,
  ComposedHddFlashReport,
  HddFlashProgressEvent,
  SafeTargetDiskInfo,
  TvCalibrationBundleReport,
} from '@/models';
import {
  applyMainTbcBypasses,
  inspectRegionCalibration,
  inspectSafeTargetDisks,
  subscribeHddFlashProgress,
} from '@/services/pipelineService';
import { flashComposedHddSafe } from '@/services/vaultService';
import { mintCanonicalOperationNonce } from '@/services/benchStreamService';
import type { ShowToastFn } from './sdMissionLogic';

const EXPRESS_HDD_BACKUP_DIR = 'unbrick_out/express_hdd_backup';
const DEFAULT_GUIDED_TBC_COW_OUTPUT = 'unbrick_out/MAIN3410PQ_GUIDED_TBC.bin';
const BYTES_PER_MIB = 1_048_576;

export function resolveRegionPresetForTvStandard(
  tvStandard: TvStandardSlug,
): LbsRegionPresetSlug {
  if (tvStandard === 'pal_m') return 'br_pal_m_r4';
  if (tvStandard === 'pal') return 'eu_pal_r2';
  return 'us_ntsc_r1';
}

export function buildExpectedHddConfirmToken(devicePath: string): string {
  const trimmed = devicePath.trim();
  if (!trimmed) return '';
  return `${HDD_CONFIRM_TOKEN_PREFIX}${trimmed.replace(/^\\\\\.\\/, '')}`;
}

export async function fetchGuidedSafeDisks(): Promise<readonly SafeTargetDiskInfo[]> {
  return inspectSafeTargetDisks();
}

export async function inspectExpressTvCalibration(
  tvStandard: TvStandardSlug,
): Promise<TvCalibrationBundleReport> {
  return inspectRegionCalibration({
    preset: resolveRegionPresetForTvStandard(tvStandard),
    tvStandard,
  });
}

export async function applyExpressTvTbcFix(
  tvStandard: TvStandardSlug,
  inputMainPath?: string,
): Promise<ApplyMainTbcBypassesResponse> {
  const cleanMain = inputMainPath?.trim();
  return applyMainTbcBypasses({
    applianceMode: 'digadiag_ram_tbc',
    passthroughMode: 'av_passthrough',
    tvStandard,
    ...(cleanMain
      ? {
          inputMainPath: cleanMain,
          outputMainPath: DEFAULT_GUIDED_TBC_COW_OUTPUT,
        }
      : {}),
    confirmToken: TBC_BYPASS_CONFIRM_TOKEN,
  });
}

export async function runExpressGuidedHddSetup(params: {
  readonly devicePath: string;
  readonly confirmToken: string;
  readonly allowExtended4tb?: boolean;
  readonly onProgress: (ev: HddFlashProgressEvent) => void;
  readonly showToast: ShowToastFn;
}): Promise<ComposedHddFlashReport> {
  const unlisten = await subscribeHddFlashProgress(params.onProgress);
  try {
    const targetDev = params.devicePath.trim();
    const nonceId = await mintCanonicalOperationNonce(
      'nor_write',
      targetDev,
      'hdd_flash_composed',
      'composed_hdd',
    );
    const report = await flashComposedHddSafe({
      devicePath: targetDev,
      confirmDiskModelToken: params.confirmToken.trim(),
      backupDir: EXPRESS_HDD_BACKUP_DIR,
      applyDynamicCapacityUnlock: true,
      applyAvPassthrough: false,
      allowExtended4tb: Boolean(params.allowExtended4tb),
      nonceId,
    });
    const writtenBytes = report.p1MainBytesWritten || report.diskBytes;
    params.showToast({
      type: 'success',
      title: translate('express.guidedSetup.hddSuccessTitle'),
      message: `${report.devicePath} (${Math.round(writtenBytes / BYTES_PER_MIB)} MiB)`,
    });
    return report;
  } finally {
    unlisten();
  }
}
