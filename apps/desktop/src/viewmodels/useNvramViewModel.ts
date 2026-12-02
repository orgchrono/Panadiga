import { useCallback, useEffect, useMemo, useState } from 'react';
import { AM34_NVRAM_BASE_ADDR, AM34_NVRAM_WORD_COUNT_16BIT } from '@/constants';
import { useToast } from '@/context/ToastContext';
import { useAbortSlot } from '@/hooks/useAbortSlot';
import { translate } from '@/i18n/useTranslation';
import type { FlashSectorInfo, NvramCleanReport } from '@/models';
import {
  analyzeFlashDump,
  cleanNvramSurgical,
  patchNvramOffset,
} from '@/services/storageCryptoService';
import { emitNvramCleanedEvent } from '@/services/systemService';
import { useActiveAppStore, useAppSelector } from '@/store/hooks';
import { clearLiveNvramCapture, getLatestLiveNvramCapture } from '@/store/nvramCaptureBridge';
import { parseNvramOffsetInput } from '@/utils/formatters';
import { logger } from '@/utils/logger';
import { buildSectorMapFromReport, captureLivePicoNvramDump } from './nvram/nvramHelpers';

export { buildSectorMapFromReport };

const SECTOR_FILTER_PREDICATES: Readonly<Record<string, (s: FlashSectorInfo) => boolean>> =
  Object.freeze({
    nvram: (sector) => sector.sector_type === 'nvram_microsector',
    bgo: (sector) => sector.sector_type === 'bgo_region',
    corrupted: (sector) => sector.is_corrupted_area,
    bootloader: (sector) => sector.sector_type === 'bootloader',
    os: (sector) => sector.sector_type === 'os_firmware',
  });

function pickDefaultSector(sectors: readonly FlashSectorInfo[]): FlashSectorInfo | null {
  return (
    sectors.find((sector) => sector.is_corrupted_area) ??
    sectors.find((sector) => sector.sector_type === 'nvram_microsector') ??
    sectors[0] ??
    null
  );
}

export function useNvramViewModel() {
  const activeStore = useActiveAppStore();
  const { showToast } = useToast();
  const { acquire, release } = useAbortSlot();
  const liveCapture = useAppSelector((state) => state.nvramCapture.latestCapture);
  const [fileReport, setFileReport] = useState<NvramCleanReport | null>(null);
  const [manualSelectedSector, setSelectedSector] = useState<FlashSectorInfo | null>(null);
  const [loading, setLoading] = useState<boolean>(false);
  const [capturingLive, setCapturingLive] = useState<boolean>(false);
  const [cleaning, setCleaning] = useState<boolean>(false);
  const [fileCleanSuccess, setCleanSuccess] = useState<boolean>(false);
  const [filterType, setFilterType] = useState<string>('all');
  const [error, setError] = useState<string | null>(null);
  const [patching, setPatching] = useState<boolean>(false);
  const [patchSuccess, setPatchSuccess] = useState<boolean>(false);
  const [patchError, setPatchError] = useState<string | null>(null);
  const [customInputPath, setCustomInputPath] = useState<string>('');

  const report = useMemo(() => liveCapture?.report ?? fileReport, [liveCapture, fileReport]);
  const sectorMap = useMemo(() => (report ? buildSectorMapFromReport(report) : []), [report]);
  const selectedSector = useMemo(() => {
    if (
      manualSelectedSector &&
      sectorMap.some((sector) => sector.index === manualSelectedSector.index)
    ) {
      return manualSelectedSector;
    }
    return pickDefaultSector(sectorMap);
  }, [manualSelectedSector, sectorMap]);
  const cleanSuccess = useMemo(
    () => (liveCapture ? liveCapture.report.nvram_non_ff_bytes === 0 : fileCleanSuccess),
    [liveCapture, fileCleanSuccess],
  );

  const loadAnalysis = useCallback(
    async (explicitPath?: string) => {
      const controller = acquire();
      setLoading(true);
      setError(null);
      const targetPath = (explicitPath ?? '').trim() || undefined;
      try {
        const data = await analyzeFlashDump(targetPath);
        if (controller.signal.aborted) return;
        setFileReport(data);
        const isCleaned = data.nvram_non_ff_bytes === 0;
        setCleanSuccess(isCleaned);
        if (!getLatestLiveNvramCapture(activeStore)) {
          emitNvramCleanedEvent(isCleaned);
        }
      } catch (err) {
        if (!controller.signal.aborted && !getLatestLiveNvramCapture(activeStore)) {
          const msg = err instanceof Error ? err.message : String(err);
          setError(msg);
          logger.error('NvramViewModel', 'Failed analyzing flash dump', err);
        }
      } finally {
        release(controller);
        if (!controller.signal.aborted) {
          setLoading(false);
        }
      }
    },
    [acquire, activeStore, release],
  );

  useEffect(() => {
    const controller = new AbortController();
    void Promise.resolve().then(() => {
      if (!controller.signal.aborted) {
        void loadAnalysis();
      }
    });
    return () => controller.abort();
  }, [loadAnalysis]);

  const captureFromLivePico = useCallback(
    async (
      explicitPort?: string,
      baseAddr = AM34_NVRAM_BASE_ADDR,
      wordCount = AM34_NVRAM_WORD_COUNT_16BIT,
    ) => {
      setCapturingLive(true);
      setError(null);
      try {
        const captured = await captureLivePicoNvramDump(explicitPort, baseAddr, wordCount, activeStore);
        showToast({
          type: 'success',
          title: translate('errors.nvram.liveCaptureTitle'),
          message: translate('errors.nvram.liveCaptureBytesMsg', {
            bytes: captured.captured_bytes.toLocaleString(),
            addr: captured.base_bus_address,
          }),
        });
        return captured;
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        setError(msg);
        showToast({
          type: 'error',
          title: translate('errors.nvram.liveCaptureFailedTitle'),
          message: msg,
        });
        logger.error('NvramViewModel', 'Failed live Pico NVRAM capture', err);
        return null;
      } finally {
        setCapturingLive(false);
      }
    },
    [activeStore, showToast],
  );

  const clearLiveCaptureAndReload = useCallback(async () => {
    clearLiveNvramCapture(activeStore);
    setCleanSuccess(false);
    await loadAnalysis(customInputPath);
  }, [activeStore, customInputPath, loadAnalysis]);

  const executeSurgicalClean = useCallback(async () => {
    setCleaning(true);
    setError(null);
    const cleanInput = customInputPath.trim() || undefined;
    try {
      const data = await cleanNvramSurgical(cleanInput ? { inputPath: cleanInput } : undefined);
      setFileReport(data);
      setCleanSuccess(true);
      emitNvramCleanedEvent(true);
      showToast({
        type: 'success',
        title: translate('errors.nvram.surgicalCleanBadgeTitle'),
        message: translate('errors.nvram.surgicalCleanMsg'),
      });
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setError(msg);
      showToast({
        type: 'error',
        title: translate('errors.nvram.surgicalCleanFailedTitle'),
        message: msg,
      });
      logger.error('NvramViewModel', 'Failed cleaning NVRAM', err);
    } finally {
      setCleaning(false);
    }
  }, [customInputPath, showToast]);

  const executeGuardedPatch = useCallback(
    async (params: {
      inputPath: string;
      outputPath: string;
      nvramOffset: number | string;
      patchHex: string;
    }): Promise<NvramCleanReport | null> => {
      const inputPath = params.inputPath.trim();
      const outputPath = params.outputPath.trim();
      const parsedOffset = parseNvramOffsetInput(params.nvramOffset);
      const patchHex = params.patchHex.trim();
      if (!inputPath || !outputPath || !patchHex) {
        setPatchError(translate('errors.nvram.cowPatchRequiredFields'));
        return null;
      }
      if (parsedOffset === null) {
        setPatchError(translate('errors.nvram.invalidOffset'));
        return null;
      }
      if (inputPath === outputPath) {
        setPatchError(translate('errors.nvram.cowPatchSameFileBlocked'));
        return null;
      }
      setPatching(true);
      setPatchSuccess(false);
      setPatchError(null);
      try {
        const data = await patchNvramOffset({
          inputPath,
          outputPath,
          nvramOffset: parsedOffset,
          patchHex,
        });
        setFileReport(data);
        setCleanSuccess(data.nvram_non_ff_bytes === 0);
        setPatchSuccess(true);
        showToast({
          type: 'success',
          title: translate('errors.nvram.cowPatchTitle'),
          message: translate('errors.nvram.cowPatchSavedMsg', {
            path: data.output_file || outputPath,
          }),
        });
        return data;
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        setPatchError(msg);
        showToast({
          type: 'error',
          title: translate('errors.nvram.cowPatchFailedTitle'),
          message: msg,
        });
        logger.error('NvramViewModel', 'Failed guarded NVRAM CoW patch', err);
        return null;
      } finally {
        setPatching(false);
      }
    },
    [showToast],
  );

  const filteredSectors = useMemo(() => {
    const predicate = SECTOR_FILTER_PREDICATES[filterType];
    return predicate ? sectorMap.filter(predicate) : sectorMap;
  }, [filterType, sectorMap]);

  return {
    report,
    sectorMap,
    filteredSectors,
    selectedSector,
    setSelectedSector,
    loading,
    capturingLive,
    liveCapture,
    cleaning,
    cleanSuccess,
    patching,
    patchSuccess,
    patchError,
    filterType,
    setFilterType,
    error: liveCapture ? null : error,
    customInputPath,
    setCustomInputPath,
    executeSurgicalClean,
    executeGuardedPatch,
    captureFromLivePico,
    clearLiveCapture: clearLiveCaptureAndReload,
    refresh: () => loadAnalysis(customInputPath),
  };
}
