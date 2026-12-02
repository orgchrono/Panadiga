/**
 * @file viewmodels/express/sdMissionLogic.ts
 * @brief Pure orchestration, discovery, and validation helpers for Express SD Recovery missions.
 */

import { SD_DEFAULT_VOLUME_MB } from '@/constants';
import type { ToastItem } from '@/context/ToastContext';
import { translate } from '@/i18n/useTranslation';
import type {
  DigaModelProfile,
  SdCardCreatorReport,
  SdFlashProgressEvent,
  SdTargetDriveInfo,
} from '@/models';
import { mintCanonicalOperationNonce } from '@/services/benchStreamService';
import { getDigaModelCatalog, listPicoSerialPorts } from '@/services/picoService';
import { emitUnbrickCompletedEvent } from '@/services/systemService';
import {
  flashSdRecoveryCard,
  inspectSdCardTargets,
  subscribeSdFlashProgress,
} from '@/services/unbrickService';
import { logger } from '@/utils/logger';

export const EXPRESS_PROGRESS_DONE_DEFAULT = 8;

export type ShowToastFn = (toast: Omit<ToastItem, 'id'>) => void;
export type ExpressSdDriveTarget = Pick<
  SdTargetDriveInfo,
  'device_path' | 'safe_sd_target' | 'expected_confirm_token'
>;

export function formatExpressError(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

export function filterSelectableExpressModels<T extends { readonly model_id: string }>(
  catalog: readonly T[],
): T[] {
  return catalog.filter(item => item.model_id !== 'AUTO');
}

export function pickDefaultSafeSdPath(targets: readonly ExpressSdDriveTarget[]): string | null {
  return targets.find(item => item.safe_sd_target)?.device_path ?? null;
}

export async function fetchExpressSdTargets(): Promise<readonly SdTargetDriveInfo[] | null> {
  try {
    return await inspectSdCardTargets();
  } catch (err) {
    logger.warn('ExpressViewModel', 'Failed enumerating SD card targets', err);
    return null;
  }
}

export async function fetchExpressPicoPorts(): Promise<readonly string[] | null> {
  try {
    return await listPicoSerialPorts();
  } catch (err) {
    logger.warn('ExpressViewModel', 'Failed enumerating Pico serial ports', err);
    return null;
  }
}

export async function fetchInitialExpressDiscovery(): Promise<{
  readonly models: DigaModelProfile[];
  readonly targets: readonly SdTargetDriveInfo[];
  readonly ports: readonly string[];
} | null> {
  try {
    const [catalog, targets, ports] = await Promise.all([
      getDigaModelCatalog(),
      inspectSdCardTargets(),
      listPicoSerialPorts(),
    ]);
    return {
      models: filterSelectableExpressModels(catalog),
      targets,
      ports,
    };
  } catch (err) {
    logger.warn('ExpressViewModel', 'Initial Express discovery failed', err);
    return null;
  }
}

export function validateSdFlashSelection(
  sdTargetMode: 'image' | 'physical',
  selectedSdDrive: ExpressSdDriveTarget | null,
  sdConfirmToken: string,
): string | null {
  if (sdTargetMode !== 'physical') {
    return null;
  }
  if (!selectedSdDrive) {
    return translate('errors.unbrick.sdTargetRequired');
  }
  if (sdConfirmToken.trim() !== selectedSdDrive.expected_confirm_token) {
    return translate('errors.unbrick.sdConfirmRequired', {
      token: selectedSdDrive.expected_confirm_token,
    });
  }
  return null;
}

export function buildSdFlashRequest(params: {
  readonly sdTargetMode: 'image' | 'physical';
  readonly selectedSdDrive: ExpressSdDriveTarget | null;
  readonly sdConfirmToken: string;
  readonly selectedModel: string;
  readonly includePanaSd: boolean;
}) {
  return {
    ...(params.sdTargetMode === 'physical' && params.selectedSdDrive
      ? {
          devicePath: params.selectedSdDrive.device_path,
          confirmToken: params.sdConfirmToken.trim(),
        }
      : {}),
    model: params.selectedModel,
    volumeMb: SD_DEFAULT_VOLUME_MB,
    loaderProfile: 'ver061' as const,
    includePanaSd: params.includePanaSd,
  };
}

export async function runSdFlashMission(params: {
  readonly sdTargetMode: 'image' | 'physical';
  readonly selectedSdDrive: SdTargetDriveInfo | null;
  readonly sdConfirmToken: string;
  readonly selectedModel: string;
  readonly includePanaSd: boolean;
  readonly onProgress: (ev: SdFlashProgressEvent) => void;
  readonly onReport: (report: SdCardCreatorReport) => void;
  readonly showToast: ShowToastFn;
}): Promise<void> {
  const unlisten = await subscribeSdFlashProgress(params.onProgress);
  try {
    const req = buildSdFlashRequest(params);
    const devPath = req.devicePath?.trim();
    const nonceId = devPath
      ? await mintCanonicalOperationNonce(
          'sd_kit_build',
          devPath,
          'sd_flash_card',
          req.confirmToken?.trim() || 'sd_flash',
        )
      : undefined;
    const report = await flashSdRecoveryCard({ ...req, ...(nonceId ? { nonceId } : {}) });
    params.onReport(report);
    emitUnbrickCompletedEvent(true);
    params.showToast({
      type: 'success',
      title: translate('express.sdMission.toastTitle'),
      message: translate('express.sdMission.toastDone'),
    });
  } finally {
    unlisten();
  }
}
