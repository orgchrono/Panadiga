import { describe, expect, it, vi } from 'vitest';
import { act, render, waitFor } from '@testing-library/react';
import { useCallback, useEffect, type Dispatch, type SetStateAction } from 'react';
import type { PicoDeviceStatus } from '@/models';
import { emitPicoTelemetry } from '@/services/picoService';
import { store } from '@/store';
import { useAppSelector } from '@/store/hooks';
import { getPicoSessionSnapshot, updatePicoSessionStatus } from '@/store/picoSessionBridge';
import { DEFAULT_DISCONNECTED_STATUS } from './stateHelpers';
import { usePicoTelemetryEffects } from './usePicoTelemetryEffects';

const NOMINAL_VDD_VOLTS = 3.29;
const MAX_FINITE_RENDERS = 6;

interface TelemetryLoopHarnessProps {
  readonly onRender: () => void;
}

const TelemetryLoopHarness: React.FC<TelemetryLoopHarnessProps> = ({ onRender }) => {
  onRender();
  const deviceStatus = useAppSelector((s) => s.picoSession.status);

  useEffect(() => {
    updatePicoSessionStatus({
      ...DEFAULT_DISCONNECTED_STATUS,
      connected: true,
      port: 'COM10',
      vdd_volts: NOMINAL_VDD_VOLTS,
      target_powered: true,
      core_state: 'RUNNING',
    });
  }, []);

  const setDeviceStatus = useCallback<Dispatch<SetStateAction<PicoDeviceStatus | null>>>(
    (updater) => {
      const next =
        typeof updater === 'function' ? updater(getPicoSessionSnapshot().status) : updater;
      updatePicoSessionStatus(next);
    },
    [],
  );

  usePicoTelemetryEffects({
    deviceStatus,
    setDeviceStatus,
    isLoading: false,
    applyMeasuredVoltage: vi.fn(),
    refreshPorts: vi.fn(async () => {}),
    refreshModelCatalog: vi.fn(async () => {}),
    pollDeviceStatus: vi.fn(async () => {}),
  });

  return <div data-testid="telemetry-connected">{String(Boolean(deviceStatus?.connected))}</div>;
};

describe('usePicoTelemetryEffects B1 regression guard', () => {
  it('converges in finite renders when Pico is connected and ignores duplicate telemetry payloads', async () => {
    const renderCounter = vi.fn();
    render(<TelemetryLoopHarness onRender={renderCounter} />);

    await waitFor(() => {
      expect(store.getState().shell.hardwareStatus).toEqual({
        connected: true,
        vdd_volts: NOMINAL_VDD_VOLTS,
      });
    });

    const initialRenderCount = renderCounter.mock.calls.length;
    expect(initialRenderCount).toBeLessThanOrEqual(MAX_FINITE_RENDERS);

    const payload: PicoDeviceStatus = {
      ...DEFAULT_DISCONNECTED_STATUS,
      connected: true,
      port: 'COM10',
      vdd_volts: NOMINAL_VDD_VOLTS,
      target_powered: true,
      core_state: 'RUNNING',
      last_keepalive: 'OK',
    };
    act(() => {
      emitPicoTelemetry(payload);
      emitPicoTelemetry(payload);
    });

    await waitFor(() => {
      expect(store.getState().picoSession.status?.last_keepalive).toBe('OK');
    });

    expect(renderCounter.mock.calls.length - initialRenderCount).toBeLessThanOrEqual(2);
  });
});
