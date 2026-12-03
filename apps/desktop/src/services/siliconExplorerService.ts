/**
 * @file services/siliconExplorerService.ts
 * @brief Typed Tauri 2 IPC client for Hot Bare-Metal Silicon Explorer (`ndb>` over PicoFW BRIDGE).
 */

import { HEX32_PAD_WIDTH, MAX_U32_VALUE } from '@/constants';
import type {
  NdbBcuFault,
  NdbDdResult,
  NdbLogReplaySummary,
  NdbWriteEcho,
  RollbackReport,
  SiliconAccessKind,
  SiliconBarrierCheck,
  SiliconEvidenceKind,
  SiliconPatchWidth,
  VolatileDiffEntry,
  VolatileDiffReport,
} from '@/models';
import { invokeCommandValidated } from './ipc';
import {
  ndbDdResultSchema,
  ndbLogReplaySummarySchema,
  rollbackReportSchema,
  siliconBarrierCheckSchema,
  volatileDiffEntryListSchema,
  volatileDiffReportSchema,
} from './ipcSchemas';

export type {
  NdbBcuFault,
  NdbDdResult,
  NdbLogReplaySummary,
  NdbWriteEcho,
  RollbackReport,
  SiliconAccessKind,
  SiliconBarrierCheck,
  SiliconEvidenceKind,
  SiliconPatchWidth,
  VolatileDiffEntry,
  VolatileDiffReport,
};

const HEX_RADIX = 16;

export function normalizeSiliconAddrHex(raw: string): string {
  const trimmed = raw.trim();
  if (/^(?:0x)?[0-9a-fA-F]+$/.test(trimmed)) {
    const parsed = Number.parseInt(trimmed.replace(/^0x/i, ''), HEX_RADIX);
    if (Number.isFinite(parsed) && parsed >= 0 && parsed <= MAX_U32_VALUE) {
      return `0x${(parsed >>> 0).toString(HEX_RADIX).toUpperCase().padStart(HEX32_PAD_WIDTH, '0')}`;
    }
  }
  return trimmed.toUpperCase();
}

export function normalizeSiliconPatchHex(raw: string): string {
  return raw.trim().toUpperCase() || '00';
}

export const replaySiliconEvidenceLog = (
  logKind: SiliconEvidenceKind,
): Promise<NdbLogReplaySummary> =>
  invokeCommandValidated<NdbLogReplaySummary>(
    'silicon_explorer_replay_log',
    ndbLogReplaySummarySchema,
    { logKind },
  );

export const validateSiliconAddress = (
  addrHex: string,
  byteLen: number,
  accessKind: SiliconAccessKind,
): Promise<SiliconBarrierCheck> =>
  invokeCommandValidated<SiliconBarrierCheck>(
    'silicon_explorer_validate_address',
    siliconBarrierCheckSchema,
    {
      addrHex: normalizeSiliconAddrHex(addrHex),
      byteLen,
      accessKind,
    },
  );

export const diffSiliconSnapshots = (
  beforeRaw: string,
  afterRaw: string,
): Promise<VolatileDiffEntry[]> =>
  invokeCommandValidated<VolatileDiffEntry[]>(
    'silicon_explorer_diff_snapshots',
    volatileDiffEntryListSchema,
    {
      beforeRaw,
      afterRaw,
    },
  );

export const captureSiliconLiveSnapshot = (
  portName: string,
  addrHex: string,
  byteLen: number,
): Promise<NdbDdResult> =>
  invokeCommandValidated<NdbDdResult>('silicon_explorer_live_snapshot', ndbDdResultSchema, {
    portName,
    addrHex: normalizeSiliconAddrHex(addrHex),
    byteLen,
  });

export function applySiliconVolatilePatch(
  portName: string,
  addrHex: string,
  patchHex: string,
  width: SiliconPatchWidth,
  confirmVolatile: boolean,
  nonceId?: string,
): Promise<VolatileDiffReport> {
  const canonicalAddrHex = normalizeSiliconAddrHex(addrHex);
  const canonicalPatchHex = normalizeSiliconPatchHex(patchHex);
  return invokeCommandValidated<VolatileDiffReport>(
    'silicon_explorer_apply_volatile_patch',
    volatileDiffReportSchema,
    {
      portName,
      addrHex: canonicalAddrHex,
      patchHex: canonicalPatchHex,
      width,
      confirmVolatile,
      ...(nonceId ? { nonceId } : {}),
    },
  );
}

export function rollbackSiliconPatches(
  portName: string,
  nonceId?: string,
): Promise<RollbackReport> {
  return invokeCommandValidated<RollbackReport>(
    'silicon_explorer_rollback',
    rollbackReportSchema,
    {
      portName,
      ...(nonceId ? { nonceId } : {}),
    },
  );
}
