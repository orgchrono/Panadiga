import { useCallback, useEffect, useMemo } from 'react';
import { useToast } from '@/context/ToastContext';
import { translate } from '@/i18n/useTranslation';
import type { PicoBenchSectionFilter, PicoDiagnosticResult } from '@/models';
import { isAndroidNativeBridgeAvailable } from '@/services/androidBridge';
import { useActiveAppStore, useAppDispatch, useAppSelector } from '@/store/hooks';
import {
  applyPicoSessionVoltage,
  clearPicoCommandRequest,
  clearPicoSerialLine,
} from '@/store/picoSessionBridge';
import { setPicoSectionFilter } from '@/store/slices/picoSessionSlice';
import { isTargetPowered, resolveEffectiveVddVolts } from '@/utils/formatters';
import { useGdbBridge } from './useGdbBridge';
import { useHardwareSsot } from './useHardwareSsot';
import { useInCircuitErase } from './useInCircuitErase';
import { usePicoDevice } from './usePicoDevice';
import { usePicoDiagnostics } from './usePicoDiagnostics';
import { useSerialConsole } from './useSerialConsole';

/**
 * Coordinating ViewModel: Composes SSOT spec, Pico connection/transport,
 * Granular Diagnostic Studio, GDB RSP Bridge, In-Circuit Erase, and Reactive Console.
 */
export function usePicoBenchViewModel() {
  const activeStore = useActiveAppStore();
  const {
    ssot,
    isLoaded: isSsotLoaded,
    isLoading: isSsotLoading,
    error: ssotError,
    reload: reloadSsot,
  } = useHardwareSsot();

  const handleDiagnosticTelemetry = useCallback((result: PicoDiagnosticResult) => {
    if (result.vdd_volts !== null && result.vdd_volts !== undefined) {
      applyPicoSessionVoltage(result.vdd_volts, result.command_id, result.success, activeStore);
    }
  }, [activeStore]);

  const console = useSerialConsole({ onCommandTelemetry: handleDiagnosticTelemetry });
  const device = usePicoDevice({ onLog: console.addLog });
  const { setDeviceStatus } = device;

  const { showToast } = useToast();
  const diagnostics = usePicoDiagnostics({
    selectedPort: device.selectedPort,
    ssot,
    onLog: console.addLog,
    onTelemetryUpdate: handleDiagnosticTelemetry,
  });

  const dispatch = useAppDispatch();
  const queuedCommandRequest = useAppSelector((s) => s.picoSession.queuedCommandRequest);
  const queuedSerialLine = useAppSelector((s) => s.picoSession.queuedSerialLine);
  const sectionFilter = useAppSelector((s) => s.picoSession.sectionFilter);
  const executeDiagnosticCommand = diagnostics.executeCommand;
  const sendSerialLine = console.sendCommandLine;
  const addConsoleLog = console.addLog;
  const selectedPort = device.selectedPort;
  const firstAvailablePort = device.availablePorts[0] ?? '';
  const hasScannedPorts = device.hasScannedPorts;
  const selectDevicePort = device.setSelectedPort;

  const setSectionFilter = useCallback(
    (next: PicoBenchSectionFilter) => {
      dispatch(setPicoSectionFilter(next));
    },
    [dispatch],
  );

  useEffect(() => {
    if (!queuedCommandRequest || (!selectedPort && !hasScannedPorts)) return undefined;
    const controller = new AbortController();
    void Promise.resolve().then(() => {
      if (controller.signal.aborted) return;
      if (!selectedPort && firstAvailablePort) {
        selectDevicePort(firstAvailablePort);
        return;
      }
      clearPicoCommandRequest(activeStore);
      if (!selectedPort) {
        const msg = translate('errors.pipelines.nvramPortRequired');
        addConsoleLog('warn', 'HOST', msg);
        showToast({ type: 'warning', title: translate('errors.pico.noPortSelected'), message: msg });
        return;
      }
      void executeDiagnosticCommand(queuedCommandRequest.commandId, queuedCommandRequest.arg);
    });
    return () => controller.abort();
  }, [
    activeStore,
    addConsoleLog,
    executeDiagnosticCommand,
    firstAvailablePort,
    hasScannedPorts,
    queuedCommandRequest,
    selectDevicePort,
    selectedPort,
    showToast,
  ]);

  useEffect(() => {
    if (!queuedSerialLine || (!selectedPort && !hasScannedPorts)) return undefined;
    const controller = new AbortController();
    void Promise.resolve().then(() => {
      if (controller.signal.aborted) return;
      const effectivePort = selectedPort || firstAvailablePort;
      if (!selectedPort && effectivePort) {
        selectDevicePort(effectivePort);
      }
      clearPicoSerialLine(activeStore);
      if (!effectivePort) {
        const msg = translate('errors.serial.noPortSelected');
        addConsoleLog('warn', 'HOST', msg);
        showToast({ type: 'warning', title: translate('errors.pico.noPortSelected'), message: msg });
        return;
      }
      void sendSerialLine(queuedSerialLine.line, effectivePort);
    });
    return () => controller.abort();
  }, [
    activeStore,
    addConsoleLog,
    firstAvailablePort,
    hasScannedPorts,
    queuedSerialLine,
    selectDevicePort,
    selectedPort,
    sendSerialLine,
    showToast,
  ]);

  const gdb = useGdbBridge({
    selectedPort: device.selectedPort,
    onLog: console.addLog,
  });

  const erase = useInCircuitErase({
    selectedPort: device.selectedPort,
    onLog: console.addLog,
    onSuccess: useCallback(() => {
      setDeviceStatus((prev) => (prev ? { ...prev, ram_loader_injected: true } : null));
    }, [setDeviceStatus]),
  });

  const showsSection = useCallback(
    (section: Exclude<PicoBenchSectionFilter, 'all'>): boolean =>
      sectionFilter === 'all' || sectionFilter === section,
    [sectionFilter],
  );

  const effectiveDeviceStatus = useMemo(() => {
    if (!device.deviceStatus || !ssot) {
      return device.deviceStatus;
    }
    const effectiveVddVolts = resolveEffectiveVddVolts(
      device.deviceStatus.vdd_volts,
      diagnostics.latestResult?.vdd_volts,
    );
    return {
      ...device.deviceStatus,
      vdd_volts: effectiveVddVolts,
      target_powered:
        isTargetPowered(
          effectiveVddVolts,
          ssot.thresholds.min_vdd_threshold_volts,
          ssot.thresholds.max_vdd_ceiling_volts,
        ) &&
        device.deviceStatus.nsw5v_high !== false &&
        device.deviceStatus.fault_latch !== true,
    };
  }, [device.deviceStatus, diagnostics.latestResult?.vdd_volts, ssot]);

  const handleSendCommand = useCallback(
    () => console.sendCommand(device.selectedPort),
    [console, device.selectedPort],
  );

  return {
    ssot,
    isSsotLoaded,
    isSsotLoading,
    ssotError,
    reloadSsot,

    sectionFilter,
    setSectionFilter,
    showsSection,

    deviceStatus: effectiveDeviceStatus,
    isFlashing: device.isFlashing,
    availablePorts: device.availablePorts,
    selectedPort: device.selectedPort,
    setSelectedPort: device.setSelectedPort,
    transportMode: device.transportMode,
    modelCatalog: device.modelCatalog,
    selectedModel: device.selectedModel,
    selectTargetModel: device.selectTargetModel,
    refreshPorts: device.refreshPorts,
    changeBreakinMode: device.changeBreakinMode,
    toggleConnection: device.toggleConnection,
    triggerBootselReboot: device.triggerBootselReboot,
    flashPicoFirmware: device.flashPicoFirmware,
    refreshStatus: device.pollDeviceStatus,
    isVoltageSafe: device.isVoltageSafe,
    isHardwareReady: device.isHardwareReady,

    diagnosticHistory: diagnostics.history,
    latestDiagnostic: diagnostics.latestResult,
    runningCommandId: diagnostics.runningCommandId,
    isDiagnosticRunning: diagnostics.isExecuting,
    diagnosticError: diagnostics.error,
    diagnosticCategory: diagnostics.selectedCategory,
    setDiagnosticCategory: diagnostics.setSelectedCategory,
    executeDiagnostic: diagnostics.executeCommand,
    clearDiagnosticHistory: diagnostics.clearHistory,

    gdbStatus: gdb.gdbStatus,
    am34Registers: gdb.am34Registers,
    gdbTelemetry: gdb.telemetry,
    isGdbStarting: gdb.isGdbStarting,
    gdbError: gdb.gdbError,
    isAndroidHost: isAndroidNativeBridgeAvailable(),
    startGdbServer: gdb.startGdbServer,
    stopGdbServer: gdb.stopGdbServer,
    launchExternalTool: gdb.launchTool,
    copyGdbCommand: gdb.copyConnectionCommand,

    isErasing: erase.isErasing,
    eraseResult: erase.eraseResult,
    injectRamLoaderAndErase: erase.injectRamLoaderAndErase,
    isBackingUp: erase.isBackingUp,
    backupResult: erase.backupResult,
    executeFirstContactBackup: erase.executeFirstContactBackup,

    logs: console.logs,
    logContainerRef: console.logContainerRef,
    commandInput: console.commandInput,
    setCommandInput: console.setCommandInput,
    sendCommand: handleSendCommand,
    clearLogs: console.clearLogs,
  };
}
