/**
 * @file viewmodels/express/useVaultDvdMission.ts
 * @brief Sub-ViewModel managing optical DVD recovery disc discovery, progress subscription,
 *        and clean-room ISO 9660 (1x) synthesis with guaranteed unlisten cleanup.
 */

import { useCallback, useState } from 'react';
import { useToast } from '@/context/ToastContext';
import { translate } from '@/i18n/useTranslation';
import type {
  DvdBurnProgressEvent,
  DvdCreatorReport,
  OpticalBurnerDriveInfo,
  PreWriteGateReport,
  SdLoaderProfile,
  StrictWorkflowStep,
} from '@/models';
import { mintCanonicalOperationNonce } from '@/services/benchStreamService';
import {
  createDvdRecoveryDisc,
  inspectOpticalBurners,
  subscribeDvdBurnProgress,
} from '@/services/vaultService';
import { formatErrorMessage } from '@/utils/formatters';
import { buildDvdRecoveryPayload } from '../strictVaultLogic';

export interface VaultDvdMissionParams {
  readonly effectiveModel: string;
  readonly loaderProfile: SdLoaderProfile;
  readonly sessionId: string | undefined;
  readonly onEmuGateReady: (gate: PreWriteGateReport) => void;
  readonly onRecordStep: (step: StrictWorkflowStep, gate?: PreWriteGateReport) => void;
}

export function useVaultDvdMission({
  effectiveModel,
  loaderProfile,
  sessionId,
  onEmuGateReady,
  onRecordStep,
}: VaultDvdMissionParams) {
  const { showToast } = useToast();
  const [opticalBurners, setOpticalBurners] = useState<readonly OpticalBurnerDriveInfo[]>([]);
  const [dvdTargetMode, setDvdTargetMode] = useState<'iso' | 'burner'>('iso');
  const [selectedBurnerId, setSelectedBurnerId] = useState('');
  const [dvdConfirmToken, setDvdConfirmToken] = useState('');
  const [dvdBusy, setDvdBusy] = useState(false);
  const [dvdProgress, setDvdProgress] = useState<DvdBurnProgressEvent | null>(null);
  const [dvdReport, setDvdReport] = useState<DvdCreatorReport | null>(null);
  const [dvdError, setDvdError] = useState<string | null>(null);

  const seedOpticalBurners = useCallback((burners: readonly OpticalBurnerDriveInfo[]) => {
    setOpticalBurners(burners);
    if (burners.length > 0) {
      setSelectedBurnerId(prev => prev || burners[0].deviceId);
    }
  }, []);

  const refreshBurners = useCallback(async () => {
    const list = await inspectOpticalBurners();
    seedOpticalBurners(list);
  }, [seedOpticalBurners]);

  const executeDvdCreate = useCallback(async () => {
    setDvdError(null);
    if (dvdTargetMode === 'burner' && !selectedBurnerId.trim()) {
      setDvdError(translate('express.dvd.noBurnerSelected'));
      return;
    }
    setDvdBusy(true);
    setDvdProgress(null);
    try {
      const unlisten = await subscribeDvdBurnProgress(ev => setDvdProgress(ev));
      try {
        const req = buildDvdRecoveryPayload({
          dvdTargetMode,
          selectedBurnerId,
          dvdConfirmToken,
          effectiveModel,
          loaderProfile,
          sessionId,
        });
        const burner = req.burnerId?.trim();
        const nonceId = burner
          ? await mintCanonicalOperationNonce(
              'sd_kit_build',
              burner,
              'dvd_burn_disc',
              req.confirmToken?.trim() || 'dvd_burn',
            )
          : undefined;
        const rep = await createDvdRecoveryDisc({ ...req, ...(nonceId ? { nonceId } : {}) });
        setDvdReport(rep);
        onEmuGateReady(rep.emuGate);
        onRecordStep('build_cleanroom_sd', rep.emuGate);
        showToast({ type: 'success', title: translate('express.dvd.successTitle') });
      } finally {
        unlisten();
      }
    } catch (err) {
      setDvdError(formatErrorMessage(err));
    } finally {
      setDvdBusy(false);
    }
  }, [
    dvdConfirmToken,
    dvdTargetMode,
    effectiveModel,
    loaderProfile,
    onEmuGateReady,
    onRecordStep,
    selectedBurnerId,
    sessionId,
    showToast,
  ]);

  return {
    opticalBurners,
    seedOpticalBurners,
    dvdTargetMode,
    setDvdTargetMode,
    selectedBurnerId,
    setSelectedBurnerId,
    dvdConfirmToken,
    setDvdConfirmToken,
    dvdBusy,
    dvdProgress,
    dvdReport,
    dvdError,
    refreshBurners,
    executeDvdCreate,
  };
}
