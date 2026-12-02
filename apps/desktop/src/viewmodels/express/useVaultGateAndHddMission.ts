/**
 * @file viewmodels/express/useVaultGateAndHddMission.ts
 * @brief Sub-ViewModel managing mandatory Mn103Vm pre-write emulation gate
 *        and composed safe HDD write lockouts for Strict Vault workflows.
 */

import { useCallback, useState } from 'react';
import { useToast } from '@/context/ToastContext';
import { translate } from '@/i18n/useTranslation';
import type {
  ComposedHddFlashReport,
  PreWriteGateReport,
  SafeTargetDiskInfo,
  SdLoaderProfile,
  StrictWorkflowStep,
} from '@/models';
import { mintCanonicalOperationNonce } from '@/services/benchStreamService';
import { flashComposedHddSafe, runPreWriteEmuGate } from '@/services/vaultService';
import { formatErrorMessage } from '@/utils/formatters';
import { buildComposedHddPayload, buildPreWriteEmuGatePayload } from '../strictVaultLogic';

export interface VaultGateAndHddMissionParams {
  readonly loaderProfile: SdLoaderProfile;
  readonly sessionId: string | undefined;
  readonly onRecordStep: (step: StrictWorkflowStep, gate?: PreWriteGateReport) => void;
}

export function useVaultGateAndHddMission({
  loaderProfile,
  sessionId,
  onRecordStep,
}: VaultGateAndHddMissionParams) {
  const { showToast } = useToast();
  const [emuGateBusy, setEmuGateBusy] = useState(false);
  const [emuGateReport, setEmuGateReport] = useState<PreWriteGateReport | null>(null);
  const [emuGateError, setEmuGateError] = useState<string | null>(null);
  const [hddTargets, setHddTargets] = useState<readonly SafeTargetDiskInfo[]>([]);
  const [hddDevicePath, setHddDevicePath] = useState('');
  const [hddConfirmToken, setHddConfirmToken] = useState('');
  const [hddBusy, setHddBusy] = useState(false);
  const [hddReport, setHddReport] = useState<ComposedHddFlashReport | null>(null);
  const [hddError, setHddError] = useState<string | null>(null);

  const seedHddTargets = useCallback(
    (disks: readonly SafeTargetDiskInfo[], defaultSafeDiskPath: string | null) => {
      setHddTargets(disks);
      if (defaultSafeDiskPath) {
        setHddDevicePath(prev => prev || defaultSafeDiskPath);
      }
    },
    [],
  );

  const executeMandatoryEmuGate = useCallback(async () => {
    setEmuGateBusy(true);
    setEmuGateError(null);
    try {
      const gate = await runPreWriteEmuGate(buildPreWriteEmuGatePayload(loaderProfile, sessionId));
      setEmuGateReport(gate);
      onRecordStep('organize_and_recompile', gate);
      showToast({ type: 'success', title: translate('express.gate.passedTitle') });
    } catch (err) {
      setEmuGateError(formatErrorMessage(err));
    } finally {
      setEmuGateBusy(false);
    }
  }, [loaderProfile, onRecordStep, sessionId, showToast]);

  const executeComposedHddFlash = useCallback(async () => {
    if (!emuGateReport?.passed) {
      setHddError(translate('express.gate.lockedAlert'));
      return;
    }
    setHddBusy(true);
    setHddError(null);
    try {
      const payload = buildComposedHddPayload({ hddDevicePath, hddConfirmToken, sessionId });
      const hddNonceId = await mintCanonicalOperationNonce(
        'nor_write',
        payload.devicePath,
        'hdd_flash_composed',
        'composed_hdd',
      );
      const rep = await flashComposedHddSafe({ ...payload, nonceId: hddNonceId });
      setHddReport(rep);
      setEmuGateReport(rep.emuGate);
      onRecordStep('emulate_and_flash', rep.emuGate);
      showToast({ type: 'success', title: translate('express.gate.hddWriteDone') });
    } catch (err) {
      setHddError(formatErrorMessage(err));
    } finally {
      setHddBusy(false);
    }
  }, [emuGateReport, hddConfirmToken, hddDevicePath, onRecordStep, sessionId, showToast]);

  return {
    emuGateBusy,
    emuGateReport,
    setEmuGateReport,
    emuGateError,
    executeMandatoryEmuGate,
    hddTargets,
    seedHddTargets,
    hddDevicePath,
    setHddDevicePath,
    hddConfirmToken,
    setHddConfirmToken,
    hddBusy,
    hddReport,
    hddError,
    executeComposedHddFlash,
  };
}
