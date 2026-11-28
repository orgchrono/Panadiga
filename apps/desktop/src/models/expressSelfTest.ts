/**
 * @file models/expressSelfTest.ts
 * @brief Domain contracts for Express Mode 1-Click Health Check & Simulator Self-Test.
 */

export type SelfTestCheckId = 'profiles' | 'emulator' | 'media' | 'probe';
export type SelfTestCheckStatus = 'pass' | 'warn' | 'fail' | 'info';

export interface SelfTestCheckResult {
  readonly id: SelfTestCheckId;
  readonly status: SelfTestCheckStatus;
  readonly detail: string;
  readonly technicalMetric?: string;
}

export interface ExpressSelfTestReport {
  readonly ranAtIso: string;
  readonly overallStatus: SelfTestCheckStatus;
  readonly standbyDetected: boolean;
  readonly checks: readonly SelfTestCheckResult[];
}
