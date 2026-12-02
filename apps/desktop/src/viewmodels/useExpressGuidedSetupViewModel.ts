/**
 * @file viewmodels/useExpressGuidedSetupViewModel.ts
 * @brief ViewModel orchestrating Express Tab 5 (PAL-M/NTSC/VHS TBC calibration & Safe Replacement HDD up to 2 TB).
 */

import { useCallback, useState } from 'react';
import { HDD_MAX_CAPACITY_GB, type TvStandardSlug } from '@/constants';
import { useToast } from '@/context/ToastContext';
import { useAsyncMountEffect } from '@/hooks/useAsyncMountEffect';
import { translate } from '@/i18n/useTranslation';
import type {
  ApplyMainTbcBypassesResponse,
  ComposedHddFlashReport,
  HddFlashProgressEvent,
  SafeTargetDiskInfo,
  TvCalibrationBundleReport,
} from '@/models';
import {
  applyExpressTvTbcFix,
  buildExpectedHddConfirmToken,
  fetchGuidedSafeDisks,
  formatExpressError,
  inspectExpressTvCalibration,
  runExpressGuidedHddSetup,
} from './expressMissionLogic';

export function useExpressGuidedSetupViewModel() {
  const { showToast } = useToast();

  // Section A: TV Standard & VHS TBC Calibration
  const [tvStandard, setTvStandard] = useState<TvStandardSlug>('pal_m');
  const [mainInputPath, setMainInputPath] = useState('');
  const [tvBusy, setTvBusy] = useState(false);
  const [tvAudit, setTvAudit] = useState<TvCalibrationBundleReport | null>(null);
  const [tvTbcResult, setTvTbcResult] = useState<ApplyMainTbcBypassesResponse | null>(null);
  const [tvError, setTvError] = useState<string | null>(null);

  // Section B: Safe Replacement HDD up to 2 TB
  const [disks, setDisks] = useState<readonly SafeTargetDiskInfo[]>([]);
  const [disksLoading, setDisksLoading] = useState(false);
  const [selectedDiskPath, setSelectedDiskPath] = useState('');
  const [confirmToken, setConfirmToken] = useState('');
  const [hddBusy, setHddBusy] = useState(false);
  const [hddProgress, setHddProgress] = useState<HddFlashProgressEvent | null>(null);
  const [hddReport, setHddReport] = useState<ComposedHddFlashReport | null>(null);
  const [hddError, setHddError] = useState<string | null>(null);

  const safeDisks = disks.filter(d => d.safe_to_flash);
  const selectedDisk = safeDisks.find(d => d.device_path === selectedDiskPath) ?? null;
  const allowExtended4tb = Boolean(selectedDisk && selectedDisk.size_gb > HDD_MAX_CAPACITY_GB);
  const expectedToken = buildExpectedHddConfirmToken(selectedDiskPath);

  const applyInitialDisks = useCallback((found: readonly SafeTargetDiskInfo[]) => {
    setDisks(found);
    const firstSafe = found.find(d => d.safe_to_flash);
    if (firstSafe) {
      setSelectedDiskPath(firstSafe.device_path);
    }
  }, []);

  const initialLoading = useAsyncMountEffect(fetchGuidedSafeDisks, applyInitialDisks);

  const refreshSafeDisks = useCallback(async () => {
    setHddError(null);
    setDisksLoading(true);
    try {
      const found = await fetchGuidedSafeDisks();
      setDisks(found);
      const firstSafe = found.find(d => d.safe_to_flash);
      if (firstSafe && !selectedDiskPath) {
        setSelectedDiskPath(firstSafe.device_path);
      }
    } catch (err) {
      setHddError(formatExpressError(err));
    } finally {
      setDisksLoading(false);
    }
  }, [selectedDiskPath]);

  const executeInspectTv = useCallback(async () => {
    setTvError(null);
    setTvBusy(true);
    try {
      const report = await inspectExpressTvCalibration(tvStandard);
      setTvAudit(report);
    } catch (err) {
      setTvError(formatExpressError(err));
    } finally {
      setTvBusy(false);
    }
  }, [tvStandard]);

  const executeApplyTbcFix = useCallback(async () => {
    setTvError(null);
    setTvBusy(true);
    try {
      const res = await applyExpressTvTbcFix(tvStandard, mainInputPath);
      setTvTbcResult(res);
      showToast({
        type: 'success',
        title: translate(
          res.cowOutputPath ? 'express.guidedSetup.tvTbcSuccessTitle' : 'express.guidedSetup.tvTbcPlanTitle',
        ),
        message:
          res.cowOutputPath ??
          translate('express.guidedSetup.tvTbcPlanDesc', {
            sites: res.appliancePlan.verified_main_passthrough_sites.length,
            steps: res.appliancePlan.steps.length,
          }),
      });
    } catch (err) {
      setTvError(formatExpressError(err));
    } finally {
      setTvBusy(false);
    }
  }, [mainInputPath, showToast, tvStandard]);

  const executeFlashSafeHdd = useCallback(async () => {
    if (!selectedDiskPath.trim() || confirmToken.trim() !== expectedToken) return;
    setHddError(null);
    setHddBusy(true);
    setHddProgress(null);
    try {
      const report = await runExpressGuidedHddSetup({
        devicePath: selectedDiskPath,
        confirmToken,
        allowExtended4tb,
        onProgress: setHddProgress,
        showToast,
      });
      setHddReport(report);
    } catch (err) {
      setHddError(formatExpressError(err));
    } finally {
      setHddBusy(false);
    }
  }, [allowExtended4tb, confirmToken, expectedToken, selectedDiskPath, showToast]);

  return {
    tvStandard,
    setTvStandard,
    mainInputPath,
    setMainInputPath,
    tvBusy,
    tvAudit,
    tvTbcResult,
    tvError,
    executeInspectTv,
    executeApplyTbcFix,
    safeDisks,
    disksLoading: disksLoading || initialLoading,
    selectedDiskPath,
    setSelectedDiskPath,
    confirmToken,
    setConfirmToken,
    expectedToken,
    hddBusy,
    hddProgress,
    hddReport,
    hddError,
    refreshSafeDisks,
    executeFlashSafeHdd,
  };
}
