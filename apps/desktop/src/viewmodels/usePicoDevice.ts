/**
 * @file viewmodels/usePicoDevice.ts
 * @brief ViewModel facade composing Pico USB/OTG/BLE transport, BOOTSEL flashing, and SSOT safety telemetry.
 */

import { useCallback, useState, type Dispatch, type SetStateAction } from 'react';
import {
  PICO_MAX_VDD_CEILING_VOLTS,
  PICO_MIN_VDD_THRESHOLD_VOLTS,
  PICO_SAFE_OPERATING_MIN_VOLTS,
} from '@/constants';
import type { DigaModelProfile, PicoDeviceStatus } from '@/models';
import { useActiveAppStore, useAppSelector } from '@/store/hooks';
import {
  applyPicoSessionVoltage,
  getPicoSessionSnapshot,
  updatePicoSessionModel,
  updatePicoSessionPort,
  updatePicoSessionStatus,
} from '@/store/picoSessionBridge';
import { isTargetPowered, isTargetVoltageNominal } from '@/utils/formatters';
import {
  DEFAULT_DISCONNECTED_STATUS,
  resolveTransportMode,
  type UsePicoDeviceOptions,
} from './picoDevice/stateHelpers';
import { usePicoBootFlash } from './picoDevice/usePicoBootFlash';
import { usePicoTelemetryEffects } from './picoDevice/usePicoTelemetryEffects';
import { usePicoTransport } from './picoDevice/usePicoTransport';

export { DEFAULT_DISCONNECTED_STATUS, resolveTransportMode, type UsePicoDeviceOptions };

/**
 * Single Responsibility: Manages Pico hardware link (Desktop USB CDC, Android USB-C OTG,
 * Bluetooth LE NUS), BOOTSEL flashing, SSOT voltage safety checks, and reactive telemetry streams.
 */
export function usePicoDevice({ onLog }: UsePicoDeviceOptions = {}) {
  const activeStore = useActiveAppStore();
  const deviceStatus = useAppSelector((s) => s.picoSession.status);
  const selectedPort = useAppSelector((s) => s.picoSession.port);
  const selectedModel = useAppSelector((s) => s.picoSession.model);

  const [isLoading, setIsLoading] = useState<boolean>(false);
  const [isFlashing, setIsFlashing] = useState<boolean>(false);
  const [availablePorts, setAvailablePorts] = useState<string[]>([]);
  const [hasScannedPorts, setHasScannedPorts] = useState<boolean>(false);
  const [modelCatalog, setModelCatalog] = useState<DigaModelProfile[]>([]);

  const setDeviceStatus = useCallback<Dispatch<SetStateAction<PicoDeviceStatus | null>>>(
    (updater) => {
      const next =
        typeof updater === 'function' ? updater(getPicoSessionSnapshot(activeStore).status) : updater;
      updatePicoSessionStatus(next, activeStore);
    },
    [activeStore],
  );

  const setSelectedPort = useCallback<Dispatch<SetStateAction<string>>>(
    (updater) => {
      const next =
        typeof updater === 'function' ? updater(getPicoSessionSnapshot(activeStore).port) : updater;
      updatePicoSessionPort(next, activeStore);
    },
    [activeStore],
  );

  const setSelectedModel = useCallback<Dispatch<SetStateAction<string>>>(
    (updater) => {
      const next =
        typeof updater === 'function' ? updater(getPicoSessionSnapshot(activeStore).model) : updater;
      updatePicoSessionModel(next, activeStore);
    },
    [activeStore],
  );

  const applyMeasuredVoltage = useCallback(
    (vddVolts: number, commandId?: string, commandSuccess?: boolean) => {
      applyPicoSessionVoltage(vddVolts, commandId, commandSuccess, activeStore);
    },
    [activeStore],
  );

  const {
    refreshModelCatalog,
    selectTargetModel,
    refreshPorts,
    pollDeviceStatus,
    changeBreakinMode,
    toggleConnection,
  } = usePicoTransport({
    deviceStatus,
    setDeviceStatus,
    isLoading,
    setIsLoading,
    availablePorts,
    setAvailablePorts,
    setHasScannedPorts,
    selectedPort,
    setSelectedPort,
    modelCatalog,
    setModelCatalog,
    setSelectedModel,
    onLog,
  });

  const { triggerBootselReboot, flashPicoFirmware } = usePicoBootFlash({
    selectedPort,
    setSelectedPort,
    setIsFlashing,
    refreshPorts,
    toggleConnection,
    onLog,
  });

  usePicoTelemetryEffects({
    deviceStatus,
    setDeviceStatus,
    isLoading,
    applyMeasuredVoltage,
    refreshPorts,
    refreshModelCatalog,
    pollDeviceStatus,
    onLog,
  });

  const isVoltageSafe = deviceStatus
    ? isTargetVoltageNominal(
        deviceStatus.vdd_volts,
        PICO_SAFE_OPERATING_MIN_VOLTS,
        PICO_MAX_VDD_CEILING_VOLTS,
      )
    : false;
  const isHardwareReady = Boolean(
    deviceStatus?.connected &&
      isTargetPowered(deviceStatus.vdd_volts, PICO_MIN_VDD_THRESHOLD_VOLTS) &&
      deviceStatus.vdd_volts <= PICO_MAX_VDD_CEILING_VOLTS,
  );

  return {
    deviceStatus,
    setDeviceStatus,
    applyMeasuredVoltage,
    isLoading,
    isFlashing,
    availablePorts,
    hasScannedPorts,
    selectedPort,
    setSelectedPort,
    transportMode: resolveTransportMode(selectedPort),
    modelCatalog,
    selectedModel,
    selectTargetModel,
    refreshPorts,
    pollDeviceStatus,
    changeBreakinMode,
    toggleConnection,
    triggerBootselReboot,
    flashPicoFirmware,
    isVoltageSafe,
    isHardwareReady,
  };
}
