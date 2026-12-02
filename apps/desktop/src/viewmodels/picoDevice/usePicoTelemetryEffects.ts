/**
 * @file viewmodels/picoDevice/usePicoTelemetryEffects.ts
 * @brief Reactive telemetry stream subscription and SSOT voltage alert logging effects.
 */

import { useEffect, type Dispatch, type SetStateAction } from 'react';
import { PICO_MAX_VDD_CEILING_VOLTS, PICO_MIN_VDD_THRESHOLD_VOLTS } from '@/constants';
import { translate } from '@/i18n/useTranslation';
import type { PicoDeviceStatus } from '@/models';
import { subscribeBrowserUsbHotplug } from '@/services/browserActions';
import {
  subscribePicoDiagnosticResult,
  subscribePicoPortsChanged,
  subscribePicoTelemetry,
} from '@/services/picoService';
import { useActiveAppStore, useAppSelector } from '@/store/hooks';
import { setInitialPollDone, setLastVoltageAlertLevel } from '@/store/slices/picoSessionSlice';
import { isTargetPowered } from '@/utils/formatters';
import { registerAsyncSubscriptions } from '@/utils/subscription';
import {
  classifyVoltageAlert,
  DEFAULT_DISCONNECTED_STATUS,
  isSamePicoDeviceStatus,
  type UsePicoDeviceOptions,
} from './stateHelpers';

interface UsePicoTelemetryEffectsParams {
  deviceStatus: PicoDeviceStatus | null;
  setDeviceStatus: Dispatch<SetStateAction<PicoDeviceStatus | null>>;
  isLoading: boolean;
  applyMeasuredVoltage: (vddVolts: number, commandId?: string, commandSuccess?: boolean) => void;
  refreshPorts: (injectedPortsOrSilent?: unknown) => Promise<void>;
  refreshModelCatalog: () => Promise<void>;
  pollDeviceStatus: () => Promise<void>;
  onLog?: UsePicoDeviceOptions['onLog'];
}

export function usePicoTelemetryEffects({
  deviceStatus,
  setDeviceStatus,
  isLoading,
  applyMeasuredVoltage,
  refreshPorts,
  refreshModelCatalog,
  pollDeviceStatus,
  onLog,
}: UsePicoTelemetryEffectsParams) {
  const activeStore = useActiveAppStore();
  const lastVoltageAlertLevel = useAppSelector((s) => s.picoSession.lastVoltageAlertLevel);
  const initialPollDone = useAppSelector((s) => s.picoSession.initialPollDone);
  const sessionConnected = useAppSelector((s) => Boolean(s.picoSession.status?.connected));
  const sessionPort = useAppSelector((s) => s.picoSession.port);

  useEffect(() => {
    const controller = new AbortController();
    void Promise.resolve().then(() => {
      if (controller.signal.aborted) return;
      void refreshPorts();
      void refreshModelCatalog();
    });
    return () => controller.abort();
  }, [refreshPorts, refreshModelCatalog]);

  useEffect(() => {
    const onHardwareMutated = () => {
      void refreshPorts(true);
    };
    return subscribeBrowserUsbHotplug(onHardwareMutated, onHardwareMutated);
  }, [refreshPorts]);

  useEffect(
    () =>
      registerAsyncSubscriptions([
        () =>
          subscribePicoTelemetry((incoming) => {
            if (incoming && typeof incoming.vdd_volts === 'number') {
              setDeviceStatus((prev) => {
                if (!prev?.connected && !incoming.connected) return prev;
                const standbyOrFault =
                  !incoming.connected ||
                  incoming.nsw5v_high === false ||
                  incoming.fault_latch === true ||
                  incoming.target_powered === false;
                const preservedVdd = standbyOrFault
                  ? incoming.vdd_volts
                  : incoming.vdd_volts > 0
                    ? incoming.vdd_volts
                    : prev?.connected && incoming.connected && prev.vdd_volts > 0
                      ? prev.vdd_volts
                      : incoming.vdd_volts;
                const powered =
                  !standbyOrFault && isTargetPowered(preservedVdd, PICO_MIN_VDD_THRESHOLD_VOLTS);
                const nextStatus: PicoDeviceStatus = {
                  ...(prev || DEFAULT_DISCONNECTED_STATUS),
                  ...incoming,
                  vdd_volts: preservedVdd,
                  target_powered: powered,
                };
                return isSamePicoDeviceStatus(prev, nextStatus) ? prev : nextStatus;
              });
            }
          }).catch((err) => {
            onLog?.(
              'error',
              'PICO',
              translate('errors.pico.telemetrySubscribeFailed', { reason: String(err) }),
            );
            return () => {};
          }),
        () =>
          subscribePicoDiagnosticResult((diag) => {
            if (diag && typeof diag.vdd_volts === 'number' && diag.vdd_volts > 0) {
              applyMeasuredVoltage(diag.vdd_volts, diag.command_id, diag.success);
            }
          }),
        () =>
          subscribePicoPortsChanged((ports) => {
            if (Array.isArray(ports)) {
              void refreshPorts(ports);
            }
          }),
      ]),
    [applyMeasuredVoltage, onLog, refreshPorts, setDeviceStatus],
  );

  useEffect(() => {
    if (!deviceStatus) return undefined;
    const alertLevel = classifyVoltageAlert(deviceStatus.vdd_volts);
    if (alertLevel === lastVoltageAlertLevel) {
      return undefined;
    }

    const controller = new AbortController();
    void Promise.resolve().then(() => {
      if (controller.signal.aborted) return;
      activeStore.dispatch(setLastVoltageAlertLevel(alertLevel));
      if (alertLevel === 'over') {
        onLog?.(
          'error',
          'PICO',
          translate('errors.pico.vddOvervoltage', {
            vdd: deviceStatus.vdd_volts.toFixed(2),
            limit: PICO_MAX_VDD_CEILING_VOLTS.toFixed(2),
          }),
        );
      } else if (alertLevel === 'low') {
        onLog?.(
          'warn',
          'PICO',
          translate('errors.pico.vddUndervoltage', {
            vdd: deviceStatus.vdd_volts.toFixed(2),
            limit: PICO_MIN_VDD_THRESHOLD_VOLTS.toFixed(2),
          }),
        );
      }
    });
    return () => controller.abort();
  }, [activeStore, deviceStatus, lastVoltageAlertLevel, onLog]);

  useEffect(() => {
    if (initialPollDone || !sessionConnected || !sessionPort) return undefined;
    const controller = new AbortController();
    void Promise.resolve().then(() => {
      if (controller.signal.aborted) return;
      activeStore.dispatch(setInitialPollDone(true));
      void pollDeviceStatus();
    });
    return () => controller.abort();
  }, [activeStore, initialPollDone, pollDeviceStatus, sessionConnected, sessionPort]);

  return { isLoading };
}
