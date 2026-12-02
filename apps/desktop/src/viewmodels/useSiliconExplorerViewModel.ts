/**
 * @file viewmodels/useSiliconExplorerViewModel.ts
 * @brief MVVM closure hook for Hot Bare-Metal Silicon Explorer (ndb> evidence replay, barriers, hot diff & rollback).
 */

import { useCallback, useState } from 'react';
import { AM34_SDRAM_VOLATILE_PROBE_HEX } from '@/constants';
import { useAsyncMountEffect } from '@/hooks/useAsyncMountEffect';
import { translate } from '@/i18n/useTranslation';
import { mintCanonicalOperationNonce } from '@/services/benchStreamService';
import { listPicoSerialPorts } from '@/services/picoService';
import {
  applySiliconVolatilePatch,
  captureSiliconLiveSnapshot,
  normalizeSiliconAddrHex,
  normalizeSiliconPatchHex,
  replaySiliconEvidenceLog,
  rollbackSiliconPatches,
  validateSiliconAddress,
  type NdbDdResult,
  type NdbLogReplaySummary,
  type RollbackReport,
  type SiliconPatchWidth,
  type VolatileDiffReport,
} from '@/services/siliconExplorerService';

export type { SiliconPatchWidth };

export interface SiliconExplorerViewModel {
  readonly ports: readonly string[];
  readonly selectedPort: string;
  readonly setSelectedPort: (port: string) => void;
  readonly replaySummary: NdbLogReplaySummary | null;
  readonly liveSnapshot: NdbDdResult | null;
  readonly targetAddrHex: string;
  readonly setTargetAddrHex: (addr: string) => void;
  readonly patchHex: string;
  readonly setPatchHex: (hex: string) => void;
  readonly width: SiliconPatchWidth;
  readonly setWidth: (width: SiliconPatchWidth) => void;
  readonly confirmVolatile: boolean;
  readonly setConfirmVolatile: (checked: boolean) => void;
  readonly barrierError: string | null;
  readonly patchReport: VolatileDiffReport | null;
  readonly rollbackReport: RollbackReport | null;
  readonly statusMessage: string | null;
  readonly isLoading: boolean;
  readonly busy: boolean;
  readonly replayVolatilePatchLog: () => Promise<void>;
  readonly replayVideoOsdDiagLog: () => Promise<void>;
  readonly readLiveSnapshot: () => Promise<void>;
  readonly applyVolatilePatch: () => Promise<void>;
  readonly rollbackLastPatches: () => Promise<void>;
}

const DEFAULT_PATCH_HEX = '40F0';

function estimatePatchByteLen(patchHex: string): number {
  const clean = patchHex.replace(/^0x/i, '').replace(/[\s_]/g, '');
  return Math.max(1, Math.floor(clean.length / 2));
}

const LIVE_SNAPSHOT_DEFAULT_BYTES = 16;

export function useSiliconExplorerViewModel(): SiliconExplorerViewModel {
  const [ports, setPorts] = useState<readonly string[]>([]);
  const [selectedPort, setSelectedPort] = useState<string>('');
  const [replaySummary, setReplaySummary] = useState<NdbLogReplaySummary | null>(null);
  const [liveSnapshot, setLiveSnapshot] = useState<NdbDdResult | null>(null);
  const [targetAddrHex, setTargetAddrHex] = useState<string>(AM34_SDRAM_VOLATILE_PROBE_HEX);
  const [patchHex, setPatchHex] = useState<string>(DEFAULT_PATCH_HEX);
  const [width, setWidth] = useState<SiliconPatchWidth>('u16');
  const [confirmVolatile, setConfirmVolatile] = useState<boolean>(false);
  const [barrierError, setBarrierError] = useState<string | null>(null);
  const [patchReport, setPatchReport] = useState<VolatileDiffReport | null>(null);
  const [rollbackReport, setRollbackReport] = useState<RollbackReport | null>(null);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [busy, setBusy] = useState<boolean>(false);

  const applyPorts = useCallback((found: string[]) => {
    if (!Array.isArray(found) || found.length === 0) {
      setPorts([]);
      setSelectedPort('');
      return;
    }
    setPorts(found);
    setSelectedPort((prev) => (prev && found.includes(prev) ? prev : found[0]));
  }, []);

  const isLoading = useAsyncMountEffect(listPicoSerialPorts, applyPorts);

  const runReplay = useCallback(async (kind: 'volatile_patch' | 'video_osd_diag') => {
    setBusy(true);
    setBarrierError(null);
    try {
      const summary = await replaySiliconEvidenceLog(kind);
      setReplaySummary(summary);
      setStatusMessage(translate('silicon.statusReplayed', { source: summary.source_name }));
    } catch (err) {
      setBarrierError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }, []);

  const replayVolatilePatchLog = useCallback(() => runReplay('volatile_patch'), [runReplay]);
  const replayVideoOsdDiagLog = useCallback(() => runReplay('video_osd_diag'), [runReplay]);

  const readLiveSnapshot = useCallback(async () => {
    setBusy(true);
    setBarrierError(null);
    try {
      const barrier = await validateSiliconAddress(targetAddrHex, LIVE_SNAPSHOT_DEFAULT_BYTES, 'read');
      if (!barrier.allowed) {
        setBarrierError(barrier.reason);
        return;
      }
      const snap = await captureSiliconLiveSnapshot(selectedPort, targetAddrHex, LIVE_SNAPSHOT_DEFAULT_BYTES);
      setLiveSnapshot(snap);
      setStatusMessage(
        translate('silicon.statusLiveDd', {
          addr: barrier.normalizedAddrHex,
          bytes: String(snap.bytes.length),
        }),
      );
    } catch (err) {
      setBarrierError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }, [selectedPort, targetAddrHex]);

  const applyVolatilePatch = useCallback(async () => {
    setBusy(true);
    setBarrierError(null);
    setRollbackReport(null);
    try {
      const byteLen = estimatePatchByteLen(patchHex);
      const barrier = await validateSiliconAddress(targetAddrHex, byteLen, 'write');
      if (!barrier.allowed) {
        setBarrierError(barrier.reason);
        return;
      }
      if (!confirmVolatile) {
        setBarrierError(translate('silicon.errConfirmVolatile'));
        return;
      }
      const canonicalAddr = normalizeSiliconAddrHex(targetAddrHex);
      const canonicalPatch = normalizeSiliconPatchHex(patchHex);
      const cleanPort = selectedPort.trim().split(/\s+/)[0] ?? '';
      const cleanWidth = width.trim().toLowerCase();
      const nonceId = await mintCanonicalOperationNonce(
        'ram_probe',
        canonicalAddr,
        'ndb_volatile_patch',
        `${cleanPort}:${cleanWidth}:${canonicalPatch}`,
      );
      const report = await applySiliconVolatilePatch(
        cleanPort,
        targetAddrHex,
        patchHex,
        width,
        true,
        nonceId,
      );
      setPatchReport(report);
      setStatusMessage(
        translate('silicon.statusAppliedDiff', {
          count: String(report.changes.length),
          addr: barrier.normalizedAddrHex,
        }),
      );
    } catch (err) {
      setBarrierError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }, [confirmVolatile, patchHex, selectedPort, targetAddrHex, width]);

  const rollbackLastPatches = useCallback(async () => {
    setBusy(true);
    setBarrierError(null);
    try {
      const cleanPort = selectedPort.trim().split(/\s+/)[0] ?? '';
      const nonceId = await mintCanonicalOperationNonce(
        'ram_probe',
        'ndb_rollback',
        'ndb_rollback',
        cleanPort,
      );
      const rb = await rollbackSiliconPatches(cleanPort, nonceId);
      setRollbackReport(rb);
      setStatusMessage(
        translate('silicon.statusRollbackClean', {
          ops: String(rb.restored_ops),
          bytes: String(rb.restored_bytes),
        }),
      );
    } catch (err) {
      setBarrierError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }, [selectedPort]);

  return {
    ports,
    selectedPort,
    setSelectedPort,
    replaySummary,
    liveSnapshot,
    targetAddrHex,
    setTargetAddrHex,
    patchHex,
    setPatchHex,
    width,
    setWidth,
    confirmVolatile,
    setConfirmVolatile,
    barrierError,
    patchReport,
    rollbackReport,
    statusMessage,
    isLoading,
    busy,
    replayVolatilePatchLog,
    replayVideoOsdDiagLog,
    readLiveSnapshot,
    applyVolatilePatch,
    rollbackLastPatches,
  };
}
