/**
 * @file models/silicon.ts
 * @brief Domain models for Hot Bare-Metal Silicon Explorer (`ndb>` replay, barriers, diff & rollback).
 */

export type SiliconEvidenceKind = 'volatile_patch' | 'video_osd_diag';
export type SiliconAccessKind = 'read' | 'write';
export type SiliconPatchWidth = 'u16' | 'bytes';

export interface NdbDdResult {
  readonly base_va: number;
  readonly words: readonly number[];
  readonly bytes: readonly number[];
}

export interface NdbWriteEcho {
  readonly addr: number;
  readonly old_value: number;
  readonly new_value: number;
}

export interface NdbBcuFault {
  readonly bcberr_hex: string;
  readonly fault_address: number;
  readonly task_dump_count: number;
}

export interface VolatileDiffEntry {
  readonly addr: number;
  readonly before: number;
  readonly after: number;
}

export interface NdbLogReplaySummary {
  readonly source_name: string;
  readonly dd_reads: readonly NdbDdResult[];
  readonly write_echoes: readonly NdbWriteEcho[];
  readonly bcu_fault: NdbBcuFault | null;
  readonly standby_gate_tripped: boolean;
  readonly standby_gate_reason: string | null;
  readonly main3060np_osd_caveat: string | null;
  readonly cleaned_preview: string;
}

export interface SiliconBarrierCheck {
  readonly allowed: boolean;
  readonly normalizedAddrHex: string;
  readonly reason: string;
}

export interface VolatileDiffReport {
  readonly changes: readonly VolatileDiffEntry[];
  readonly before_snapshots: readonly NdbDdResult[];
  readonly after_snapshots: readonly NdbDdResult[];
}

export interface RollbackReport {
  readonly restored_ops: number;
  readonly restored_bytes: number;
  readonly verified_clean: boolean;
}
