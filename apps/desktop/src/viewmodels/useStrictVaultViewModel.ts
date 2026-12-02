/**
 * @file viewmodels/useStrictVaultViewModel.ts
 * @brief MVVM ViewModel orchestrating the 6-step strict deterministic Express workflow:
 *        Model/JSON Registry -> Clean-Room SD/DVD (ISO 9660 1x) -> Pico BOOTSEL ->
 *        Segregated Vault (raw/ vs frm/ vs recompiled/) -> Mandatory Mn103Vm Pre-Write Gate -> Composed Write.
 */

import { useCallback, useEffect, useState } from 'react';
import { useToast } from '@/context/ToastContext';
import { translate } from '@/i18n/useTranslation';
import type {
  FlashReport,
  PicoUf2Variant,
  PreWriteGateReport,
  ResolvedModelProfile,
  SdLoaderProfile,
  StrictWorkflowStep,
  VaultBucket,
  VaultSessionManifest,
} from '@/models';
import { mintCanonicalOperationNonce } from '@/services/benchStreamService';
import { detectPicoBootselDrives, flashPicoFirmwareUf2 } from '@/services/picoService';
import {
  ingestVaultFile,
  initVaultSession,
  markVaultWorkflowStep,
} from '@/services/vaultService';
import { formatErrorMessage } from '@/utils/formatters';
import { logger } from '@/utils/logger';
import { useVaultDvdMission } from './express/useVaultDvdMission';
import { useVaultGateAndHddMission } from './express/useVaultGateAndHddMission';
import {
  appendArtifactRecord,
  appendUniqueStep,
  buildVaultIngestPayload,
  DEFAULT_INGEST_SAMPLE,
  DEFAULT_MODEL_ID,
  loadStrictVaultDiscovery,
} from './strictVaultLogic';

export function useStrictVaultViewModel(selectedModel: string) {
  const { showToast } = useToast();
  const effectiveModel = selectedModel.trim() || DEFAULT_MODEL_ID;

  const [loaderProfile, setLoaderProfile] = useState<SdLoaderProfile>('ver061');
  const [resolvedProfile, setResolvedProfile] = useState<ResolvedModelProfile | null>(null);
  const [isLoading, setIsLoading] = useState(false);

  const [activeSession, setActiveSession] = useState<VaultSessionManifest | null>(null);
  const [sessionBusy, setSessionBusy] = useState(false);
  const [sessionError, setSessionError] = useState<string | null>(null);

  const [bootselDrives, setBootselDrives] = useState<readonly string[]>([]);
  const [uf2Variant, setUf2Variant] = useState<PicoUf2Variant>('rp2040');
  const [uf2Busy, setUf2Busy] = useState(false);
  const [uf2Report, setUf2Report] = useState<FlashReport | null>(null);
  const [uf2Error, setUf2Error] = useState<string | null>(null);

  const [ingestPathInput, setIngestPathInput] = useState(DEFAULT_INGEST_SAMPLE);
  const [ingestBucketOverride, setIngestBucketOverride] = useState<'auto' | VaultBucket>('auto');
  const [ingestBusy, setIngestBusy] = useState(false);
  const [ingestError, setIngestError] = useState<string | null>(null);

  const recordStepCompleted = useCallback((step: StrictWorkflowStep, gate?: PreWriteGateReport) => {
    setActiveSession(prev =>
      prev
        ? {
            ...prev,
            completedSteps: appendUniqueStep(prev.completedSteps, step),
            ...(gate ? { lastEmuGate: gate } : {}),
          }
        : prev,
    );
  }, []);

  const gateAndHdd = useVaultGateAndHddMission({
    loaderProfile,
    sessionId: activeSession?.sessionId,
    onRecordStep: recordStepCompleted,
  });

  const dvd = useVaultDvdMission({
    effectiveModel,
    loaderProfile,
    sessionId: activeSession?.sessionId,
    onEmuGateReady: gateAndHdd.setEmuGateReport,
    onRecordStep: recordStepCompleted,
  });

  const { seedOpticalBurners } = dvd;
  const { seedHddTargets, setEmuGateReport } = gateAndHdd;

  useEffect(() => {
    const controller = new AbortController();
    void Promise.resolve().then(async () => {
      if (controller.signal.aborted) return;
      setIsLoading(true);
      try {
        const res = await loadStrictVaultDiscovery(effectiveModel);
        if (controller.signal.aborted) return;
        setResolvedProfile(res.profile);
        seedOpticalBurners(res.burners);
        seedHddTargets(res.disks, res.defaultSafeDiskPath);
        setBootselDrives(res.drives);
      } catch (err) {
        logger.warn('StrictVaultViewModel', 'Relational hardware profile load warning', err);
      } finally {
        if (!controller.signal.aborted) setIsLoading(false);
      }
    });
    return () => controller.abort();
  }, [effectiveModel, seedHddTargets, seedOpticalBurners]);

  const initializeVaultSession = useCallback(async () => {
    setSessionBusy(true);
    setSessionError(null);
    try {
      const manifest = await initVaultSession({ modelId: effectiveModel, loaderProfile });
      setActiveSession(manifest);
      setEmuGateReport(manifest.lastEmuGate);
      showToast({ type: 'success', title: translate('express.vault.sessionReady'), message: manifest.sessionId });
    } catch (err) {
      setSessionError(formatErrorMessage(err));
    } finally {
      setSessionBusy(false);
    }
  }, [effectiveModel, loaderProfile, setEmuGateReport, showToast]);

  const detectBootsel = useCallback(async () => {
    setBootselDrives(await detectPicoBootselDrives());
  }, []);

  const flashPicoUf2 = useCallback(async () => {
    setUf2Busy(true);
    setUf2Error(null);
    try {
      const uf2Id = uf2Variant.trim() || 'auto';
      const rep = await flashPicoFirmwareUf2(
        uf2Variant,
        await mintCanonicalOperationNonce('nor_write', uf2Id, 'pico_uf2', uf2Id),
      );
      setUf2Report(rep);
      if (activeSession) await markVaultWorkflowStep(activeSession.sessionId, 'setup_pico_probe');
      recordStepCompleted('setup_pico_probe');
    } catch (err) {
      setUf2Error(formatErrorMessage(err));
    } finally {
      setUf2Busy(false);
    }
  }, [activeSession, recordStepCompleted, uf2Variant]);

  const ingestIntoVault = useCallback(async () => {
    const cleanPath = ingestPathInput.trim();
    if (!cleanPath) {
      setIngestError(translate('express.vault.pathRequired'));
      return;
    }
    setIngestBusy(true);
    setIngestError(null);
    try {
      const targetSession =
        activeSession ?? (await initVaultSession({ modelId: effectiveModel, loaderProfile }));
      if (!activeSession) setActiveSession(targetSession);
      const rec = await ingestVaultFile(
        buildVaultIngestPayload({ sessionId: targetSession.sessionId, cleanPath, ingestBucketOverride }),
      );
      setActiveSession(prev => appendArtifactRecord(prev ?? targetSession, rec));
    } catch (err) {
      setIngestError(formatErrorMessage(err));
    } finally {
      setIngestBusy(false);
    }
  }, [activeSession, effectiveModel, ingestBucketOverride, ingestPathInput, loaderProfile]);

  return {
    loaderProfile, setLoaderProfile, resolvedProfile, isLoading, activeSession, sessionBusy, sessionError,
    initializeVaultSession, recordStepCompleted,
    opticalBurners: dvd.opticalBurners, dvdTargetMode: dvd.dvdTargetMode, setDvdTargetMode: dvd.setDvdTargetMode,
    selectedBurnerId: dvd.selectedBurnerId, setSelectedBurnerId: dvd.setSelectedBurnerId,
    dvdConfirmToken: dvd.dvdConfirmToken, setDvdConfirmToken: dvd.setDvdConfirmToken,
    dvdBusy: dvd.dvdBusy, dvdProgress: dvd.dvdProgress, dvdReport: dvd.dvdReport, dvdError: dvd.dvdError,
    refreshBurners: dvd.refreshBurners, executeDvdCreate: dvd.executeDvdCreate,
    bootselDrives, uf2Variant, setUf2Variant, uf2Busy, uf2Report, uf2Error, detectBootsel, flashPicoUf2,
    ingestPathInput, setIngestPathInput, ingestBucketOverride, setIngestBucketOverride,
    ingestBusy, ingestError, ingestIntoVault,
    emuGateBusy: gateAndHdd.emuGateBusy, emuGateReport: gateAndHdd.emuGateReport,
    emuGateError: gateAndHdd.emuGateError, executeMandatoryEmuGate: gateAndHdd.executeMandatoryEmuGate,
    hddTargets: gateAndHdd.hddTargets, hddDevicePath: gateAndHdd.hddDevicePath,
    setHddDevicePath: gateAndHdd.setHddDevicePath, hddConfirmToken: gateAndHdd.hddConfirmToken,
    setHddConfirmToken: gateAndHdd.setHddConfirmToken, hddBusy: gateAndHdd.hddBusy,
    hddReport: gateAndHdd.hddReport, hddError: gateAndHdd.hddError,
    executeComposedHddFlash: gateAndHdd.executeComposedHddFlash,
  };
}
