import { useCallback, useEffect, useState } from 'react';
import { TELEMETRY_POLL_INTERVAL_MS } from '@/constants';
import { translate } from '@/i18n/useTranslation';
import type {
  Am34RegisterState,
  GdbBridgeStatus,
  GdbPacketTelemetryEvent,
  SerialLogEntry,
} from '@/models';
import { mintCanonicalOperationNonce } from '@/services/benchStreamService';
import { copyToClipboard } from '@/services/browserActions';
import {
  getAm34Registers,
  getGdbBridgeStatus,
  getGdbTelemetry,
  launchExternalTool,
  startGdbBridge,
  stopGdbBridge,
  type ExternalToolId,
} from '@/services/picoService';
import { useActiveAppStore } from '@/store/hooks';
import { updatePicoSessionGdbStatus } from '@/store/picoSessionBridge';
import { getRuntimeSettingsSnapshot } from '@/store/runtimeSettingsBridge';
import { logger } from '@/utils/logger';
import { extractCanonicalPortTarget } from '@/utils/portName';

export interface UseGdbBridgeOptions {
  selectedPort: string;
  onLog?: (level: SerialLogEntry['level'], source: SerialLogEntry['source'], message: string) => void;
}

/**
 * Closed algebraic state machine for GDB RSP server bridge lifecycle.
 * Eliminates illegal states at compile time (ADTs / Discriminated Union).
 */
export type GdbBridgeState =
  | { status: 'stopped' }
  | { status: 'starting'; listenAddr: string }
  | { status: 'running'; listenAddr: string; clientCount: number }
  | { status: 'error'; message: string };

/**
 * Single Responsibility: Manages the GDB RSP TCP server bridge lifecycle, AM34 register file,
 * and introspective RSP telemetry stream.
 */
export function useGdbBridge({ selectedPort, onLog }: UseGdbBridgeOptions) {
  const activeStore = useActiveAppStore();
  const [gdbStatus, setGdbStatus] = useState<GdbBridgeStatus | null>(null);
  const [am34Registers, setAm34Registers] = useState<Am34RegisterState | null>(null);
  const [telemetry, setTelemetry] = useState<GdbPacketTelemetryEvent[]>([]);
  const [state, setState] = useState<GdbBridgeState>({ status: 'stopped' });

  const isGdbStarting = state.status === 'starting';

  const pollGdbState = useCallback(
    async (signal?: AbortSignal) => {
      const activeSignal = signal instanceof AbortSignal ? signal : undefined;
      if (activeSignal?.aborted) return;
      try {
        const gdb = await getGdbBridgeStatus();
        if (activeSignal?.aborted) return;
        setGdbStatus(gdb);
        if (gdb?.running) {
          setState({
            status: 'running',
            listenAddr: gdb.listen_addr,
            clientCount: gdb.connected_clients,
          });
          updatePicoSessionGdbStatus(true, gdb.listen_addr, activeStore);
          const [regs, events] = await Promise.all([
            getAm34Registers(),
            getGdbTelemetry().catch(() => []),
          ]);
          if (activeSignal?.aborted) return;
          setAm34Registers(regs);
          if (events) {
            setTelemetry(events);
          }
        } else {
          setState((prev) => (prev.status === 'starting' ? prev : { status: 'stopped' }));
          updatePicoSessionGdbStatus(
            false,
            getRuntimeSettingsSnapshot(activeStore).serial.gdb_listen_addr,
            activeStore,
          );
        }
      } catch (err) {
        if (!activeSignal?.aborted) {
          logger.warn('GdbBridge', 'Failed querying GDB status', err);
        }
      }
    },
    [activeStore],
  );

  const reportGdbFailure = useCallback(
    (key: 'errors.pico.gdbStartFailed' | 'errors.pico.gdbStopFailed', err: unknown) => {
      const errMsg = err instanceof Error ? err.message : String(err);
      setState({ status: 'error', message: errMsg });
      updatePicoSessionGdbStatus(
        false,
        getRuntimeSettingsSnapshot(activeStore).serial.gdb_listen_addr,
        activeStore,
      );
      onLog?.('error', 'HOST', translate(key, { reason: errMsg }));
    },
    [activeStore, onLog],
  );

  const startGdbServer = useCallback(
    async (listenAddr = getRuntimeSettingsSnapshot(activeStore).serial.gdb_listen_addr) => {
      const targetPort = selectedPort || 'AUTO';
      setState({ status: 'starting', listenAddr });
      onLog?.(
        'info',
        'HOST',
        translate('errors.pico.gdbStarting', {
          addr: listenAddr,
          port: selectedPort || translate('errors.pico.gdbAutoStubPort'),
        }),
      );
      try {
        const nonceId = await mintCanonicalOperationNonce(
          'ram_probe',
          extractCanonicalPortTarget(targetPort),
          'gdb_bridge',
          listenAddr.trim(),
        );
        const status = await startGdbBridge(listenAddr, targetPort, nonceId);
        setGdbStatus(status);
        setState({
          status: 'running',
          listenAddr: status.listen_addr,
          clientCount: status.connected_clients,
        });
        updatePicoSessionGdbStatus(true, status.listen_addr, activeStore);
        onLog?.(
          'success',
          'HOST',
          translate('errors.pico.gdbStarted', {
            port: status.port_name,
            addr: status.listen_addr || listenAddr,
          }),
        );
      } catch (err) {
        reportGdbFailure('errors.pico.gdbStartFailed', err);
      }
    },
    [activeStore, selectedPort, onLog, reportGdbFailure],
  );

  const stopGdbServer = useCallback(async () => {
    onLog?.('warn', 'HOST', translate('errors.pico.gdbStopping'));
    try {
      const status = await stopGdbBridge();
      setGdbStatus(status);
      setState({ status: 'stopped' });
      updatePicoSessionGdbStatus(
        false,
        getRuntimeSettingsSnapshot(activeStore).serial.gdb_listen_addr,
        activeStore,
      );
      onLog?.('info', 'HOST', translate('errors.pico.gdbStopped'));
    } catch (err) {
      reportGdbFailure('errors.pico.gdbStopFailed', err);
    }
  }, [activeStore, onLog, reportGdbFailure]);

  const launchTool = useCallback(
    async (tool: ExternalToolId) => {
      onLog?.(
        'info',
        'HOST',
        translate('errors.pico.gdbLaunchingTool', { tool: tool.toUpperCase() }),
      );
      try {
        const msg = await launchExternalTool(tool);
        onLog?.('success', 'HOST', msg);
      } catch (err) {
        onLog?.(
          'error',
          'HOST',
          translate('errors.pico.gdbToolFailed', { tool, reason: String(err) }),
        );
      }
    },
    [onLog],
  );

  useEffect(() => {
    const controller = new AbortController();
    void Promise.resolve().then(() => {
      if (!controller.signal.aborted) {
        void pollGdbState(controller.signal);
      }
    });
    const interval = setInterval(() => {
      if (!controller.signal.aborted) {
        void pollGdbState(controller.signal);
      }
    }, TELEMETRY_POLL_INTERVAL_MS);
    return () => {
      controller.abort();
      clearInterval(interval);
    };
  }, [pollGdbState]);

  const copyConnectionCommand = useCallback((cmd: string) => {
    void copyToClipboard(cmd);
  }, []);

  return {
    state,
    gdbStatus,
    am34Registers,
    telemetry,
    isLoading: isGdbStarting,
    isGdbStarting,
    gdbError: state.status === 'error' ? state.message : null,
    startGdbServer,
    stopGdbServer,
    pollGdbState,
    launchTool,
    copyConnectionCommand,
  };
}
