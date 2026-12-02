/**
 * High-Fidelity Mock Command Dispatcher & Reactive Stream Simulator
 * Single Responsibility: Thin router delegating domain IPC calls to `mocks/` handlers
 * when running in Browser/Workbench Demo Mode or headless Vitest/Playwright suites.
 */

import {
  handleMockBenchExtensionsCommand,
  resetMockBenchExtensionsState,
} from './mockBenchExtensionsHandlers';
import { handleMockCalibrationCommand } from './mockCalibrationHandlers';
import { handleMockCryptoCommand } from './mockCryptoHandlers';
import { resetMockEventBus, subscribeMockChannel } from './mockEventBus';
import { handleMockHddCommand } from './mockHddHandlers';
import { handleMockIrCommand } from './mockIrHandlers';
import { mockPicoState } from './mockPicoFixtures';
import { handleMockPicoCommand, buildMockPicoStatus } from './mockPicoHandlers';
import {
  handleMockStudioExplorerCommand,
  resetMockStudioExplorerState,
} from './mockStudioExplorerHandlers';
import { handleMockSystemCommand } from './mockSystemHandlers';
import { handleMockUnbrickCommand } from './mockUnbrickHandlers';
import { handleMockVaultCommand } from './mockVaultHandlers';

export function resetAllMockStates(): void {
  resetMockBenchExtensionsState();
  resetMockStudioExplorerState();
  resetMockEventBus();
  mockPicoState.reset();
}

type MockDomainHandler = (cmd: string, args?: Record<string, unknown>) => unknown | undefined;

const DOMAIN_HANDLERS: MockDomainHandler[] = [
  handleMockSystemCommand,
  handleMockHddCommand,
  handleMockCryptoCommand,
  handleMockPicoCommand,
  handleMockBenchExtensionsCommand,
  handleMockStudioExplorerCommand,
  handleMockUnbrickCommand,
  handleMockCalibrationCommand,
  handleMockIrCommand,
  handleMockVaultCommand,
];

export async function handleMockCommand<T>(
  cmd: string,
  args?: Record<string, unknown>
): Promise<T> {
  await Promise.resolve();

  for (const handler of DOMAIN_HANDLERS) {
    const result = handler(cmd, args);
    if (result !== undefined) {
      return result as T;
    }
  }

  throw new Error(`Unhandled mock IPC command: ${cmd}`);
}

export function subscribeMockEventStream<T>(
  eventName: string,
  handler: (payload: T) => void
): () => void {
  const unsubChannel = subscribeMockChannel(eventName, handler);
  if (eventName === 'pico://telemetry') {
    const interval = setInterval(() => {
      const statusPayload: unknown = buildMockPicoStatus();
      handler(statusPayload as T);
    }, 2000);
    return () => {
      clearInterval(interval);
      unsubChannel();
    };
  }
  return unsubChannel;
}
