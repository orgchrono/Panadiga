/**
 * @file store/picoSessionBridge.ts
 * @brief Store-backed Pico session snapshot accessor & updater (replaces module-global `let` store).
 */

import type {
  PicoBenchSectionFilter,
  PicoDeviceStatus,
  PicoDiagnosticResult,
  SerialLogEntry,
} from '@/models';
import { createIdGenerator } from '@/utils/idGenerator';
import { store as defaultStore, type AppStore } from './index';
import {
  appendPicoSessionSerialLog,
  applyPicoSessionMeasuredVoltage,
  DEFAULT_DISCONNECTED_SESSION_STATUS,
  setPicoSectionFilter,
  setPicoSessionDiagnostic,
  setPicoSessionGdbStatus,
  setPicoSessionModel,
  setPicoSessionPort,
  setPicoSessionRunningCommand,
  setPicoSessionSc0Status,
  setPicoSessionSerialLogs,
  setPicoSessionStatus,
  setQueuedPicoCommandRequest,
  setQueuedPicoSerialLine,
} from './slices/picoSessionSlice';
import { applyTelemetryStatus } from './slices/shellSlice';

export { DEFAULT_DISCONNECTED_SESSION_STATUS };

const nextCommandRequestId = createIdGenerator('pico-cmd');
const nextSerialLineId = createIdGenerator('pico-line');

export function getPicoSessionSnapshot(targetStore: AppStore = defaultStore) {
  return targetStore.getState().picoSession;
}

export function updatePicoSessionStatus(
  nextStatus: PicoDeviceStatus | null,
  targetStore: AppStore = defaultStore,
): void {
  targetStore.dispatch(setPicoSessionStatus(nextStatus));
  if (nextStatus) {
    targetStore.dispatch(applyTelemetryStatus(nextStatus));
  }
}

export function updatePicoSessionPort(
  nextPort: string,
  targetStore: AppStore = defaultStore,
): void {
  targetStore.dispatch(setPicoSessionPort(nextPort));
}

export function updatePicoSessionModel(
  nextModel: string,
  targetStore: AppStore = defaultStore,
): void {
  targetStore.dispatch(setPicoSessionModel(nextModel));
}

export function updatePicoSessionDiagnostic(
  diagnostic: PicoDiagnosticResult | null,
  targetStore: AppStore = defaultStore,
): void {
  targetStore.dispatch(setPicoSessionDiagnostic(diagnostic));
}

export function updatePicoSessionRunningCommand(
  commandId: string | null,
  targetStore: AppStore = defaultStore,
): void {
  targetStore.dispatch(setPicoSessionRunningCommand(commandId));
}

export function updatePicoSessionSerialLogs(
  logs: readonly SerialLogEntry[],
  targetStore: AppStore = defaultStore,
): void {
  targetStore.dispatch(setPicoSessionSerialLogs(logs));
}

export function appendPicoSessionLog(
  entry: SerialLogEntry,
  cap: number,
  targetStore: AppStore = defaultStore,
): void {
  targetStore.dispatch(appendPicoSessionSerialLog({ entry, cap }));
}

export function applyPicoSessionVoltage(
  vddVolts: number,
  commandId?: string,
  commandSuccess?: boolean,
  targetStore: AppStore = defaultStore,
): void {
  targetStore.dispatch(applyPicoSessionMeasuredVoltage({ vddVolts, commandId, commandSuccess }));
  const nextStatus = targetStore.getState().picoSession.status;
  if (nextStatus) {
    targetStore.dispatch(applyTelemetryStatus(nextStatus));
  }
}

export function updatePicoSessionGdbStatus(
  running: boolean,
  listenAddr: string,
  targetStore: AppStore = defaultStore,
): void {
  targetStore.dispatch(setPicoSessionGdbStatus({ running, listenAddr }));
}

export function updatePicoSessionSc0Status(
  active: boolean,
  targetStore: AppStore = defaultStore,
): void {
  targetStore.dispatch(setPicoSessionSc0Status(active));
}

export function enqueuePicoCommandRequest(
  commandId: string,
  arg?: string,
  targetStore: AppStore = defaultStore,
): void {
  targetStore.dispatch(
    setQueuedPicoCommandRequest(
      arg !== undefined
        ? { id: nextCommandRequestId(), commandId, arg }
        : { id: nextCommandRequestId(), commandId },
    ),
  );
}

export function clearPicoCommandRequest(targetStore: AppStore = defaultStore): void {
  targetStore.dispatch(setQueuedPicoCommandRequest(null));
}

export function enqueuePicoSerialLine(
  line: string,
  targetStore: AppStore = defaultStore,
): void {
  targetStore.dispatch(setQueuedPicoSerialLine({ id: nextSerialLineId(), line }));
}

export function clearPicoSerialLine(targetStore: AppStore = defaultStore): void {
  targetStore.dispatch(setQueuedPicoSerialLine(null));
}

export function requestPicoBenchSection(
  section: PicoBenchSectionFilter,
  targetStore: AppStore = defaultStore,
): void {
  targetStore.dispatch(setPicoSectionFilter(section));
}
