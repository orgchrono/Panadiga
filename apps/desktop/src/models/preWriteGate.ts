/**
 * @file models/preWriteGate.ts
 * @brief Shared Pre-Write Mn103Vm Safety Gate DTOs (decoupled from vault/unbrick barrels to keep import graph acyclic).
 */

export interface PreWriteCheckItem {
  readonly id: string;
  readonly passed: boolean;
  readonly detail: string;
}

export interface PreWriteGateReport {
  readonly passed: boolean;
  readonly artifactKind: string;
  readonly artifactSha256: string;
  readonly iplUntouched: boolean;
  readonly lethalMmioBlocked: boolean;
  readonly executedSteps: number;
  readonly checks: readonly PreWriteCheckItem[];
  readonly notes: readonly string[];
}
