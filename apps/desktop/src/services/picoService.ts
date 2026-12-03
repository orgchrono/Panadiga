/**
 * @file services/picoService.ts
 * @brief Domain RPC & event-stream facade for Raspberry Pi Pico (P7501 UART, OCD, BOOTSEL, SC0 & GDB).
 */

import type {
  Am34RegisterState,
  ColdBreakinMode,
  DigaModelProfile,
  FirstContactBackupResult,
  FlashReport,
  GdbBridgeStatus,
  GdbPacketTelemetryEvent,
  InCircuitNvramEraseResult,
  LiveNvramCaptureEvent,
  PicoDeviceStatus,
  PicoDiagnosticResult,
  PicoUf2Variant,
  ReactiveSerialEvent,
  Sc0BridgeDataEvent,
  Sc0BridgeInputMode,
  Sc0BridgeStatus,
} from '@/models';
import {
  emitLocalEvent,
  hasTestIpcBridge,
  invokeCommandValidated,
  isTauriEnvironment,
  listenEvent,
} from './ipc';
import {
  am34RegisterStateSchema,
  digaModelProfileListSchema,
  firstContactBackupResultSchema,
  finiteNumberSchema,
  flashReportSchema,
  gdbBridgeStatusSchema,
  gdbPacketTelemetryListSchema,
  inCircuitNvramEraseResultSchema,
  liveNvramCaptureEventSchema,
  picoConnectTestResultSchema,
  picoDeviceStatusSchema,
  picoDiagnosticResultSchema,
  sc0BridgeStatusSchema,
  stringListSchema,
  stringSchema,
  unknownSchema,
} from './ipcSchemas';

export const isPicoIpcAvailable = (): boolean => isTauriEnvironment() || hasTestIpcBridge();

export const listPicoSerialPorts = (): Promise<string[]> =>
  invokeCommandValidated<string[]>('list_pico_serial_ports', stringListSchema);

export const getDigaModelCatalog = (): Promise<DigaModelProfile[]> =>
  invokeCommandValidated<DigaModelProfile[]>('get_diga_model_catalog', digaModelProfileListSchema);

export const getPicoStatus = (portName: string): Promise<PicoDeviceStatus> =>
  invokeCommandValidated<PicoDeviceStatus>('pico_get_status', picoDeviceStatusSchema, { portName });

export const setPicoBreakinMode = (
  portName: string,
  mode: ColdBreakinMode,
  nonceId?: string,
): Promise<PicoDeviceStatus> =>
  invokeCommandValidated<PicoDeviceStatus>('pico_set_breakin_mode', picoDeviceStatusSchema, {
    portName,
    mode,
    ...(nonceId ? { nonceId } : {}),
  });

export const setPicoTelemetryStream = (active: boolean, portName?: string): Promise<unknown> =>
  invokeCommandValidated('set_pico_telemetry_stream', unknownSchema, {
    active,
    ...(portName ? { portName } : {}),
  });

export const sendPicoSerialCommand = (
  portName: string,
  command: string,
  nonceId?: string,
): Promise<string> =>
  invokeCommandValidated<string>('pico_send_serial_command', stringSchema, {
    portName,
    command,
    ...(nonceId ? { nonceId } : {}),
  });

export const triggerPicoBootselReboot = (portName: string, nonceId?: string): Promise<string> =>
  invokeCommandValidated<string>('pico_trigger_bootsel_reboot', stringSchema, {
    portName,
    ...(nonceId ? { nonceId } : {}),
  });

export const detectPicoBootselDrives = (): Promise<string[]> =>
  invokeCommandValidated<string[]>('pico_detect_bootsel_drives', stringListSchema);

export const flashPicoFirmwareUf2 = (
  targetFamily: PicoUf2Variant,
  nonceId?: string,
): Promise<FlashReport> =>
  invokeCommandValidated<FlashReport>('pico_flash_firmware', flashReportSchema, {
    targetFamily,
    ...(nonceId ? { nonceId } : {}),
  });

export const capturePicoNvramLive = (
  portName: string,
  baseAddr: number,
  wordCount: number,
): Promise<LiveNvramCaptureEvent> =>
  invokeCommandValidated<LiveNvramCaptureEvent>('pico_capture_nvram_live', liveNvramCaptureEventSchema, {
    portName,
    baseAddr,
    wordCount,
  });

export type ExternalToolId = 'gdb' | 'ghidra' | 'ghidra_sync' | 'ghidra_mcp' | 'hxd' | 'terminal';

export interface PicoConnectTestResult {
  connected: boolean;
  port_name: string;
  baud_rate: number;
  vdd_voltage: number;
  target_powered: boolean;
  firmware_banner: string;
  message: string;
  nsw5v_high?: boolean;
  fault_latch?: boolean;
  dropouts?: number;
}

export const connectAndTestPicoPort = (
  portName: string,
  baudRate: number,
): Promise<PicoConnectTestResult> =>
  invokeCommandValidated<PicoConnectTestResult>('pico_connect_and_test', picoConnectTestResultSchema, {
    portName,
    baudRate,
  });

export const executePicoDiagnostic = (
  portName: string,
  commandId: string,
  arg?: string | null,
  nonceId?: string,
): Promise<PicoDiagnosticResult> =>
  invokeCommandValidated<PicoDiagnosticResult>('pico_execute_diagnostic', picoDiagnosticResultSchema, {
    portName,
    commandId,
    arg: arg ?? null,
    ...(nonceId ? { nonceId } : {}),
  });

export const parsePicoDiagnosticOutput = (
  commandId: string,
  rawCommand: string,
  rawOutput: string,
  elapsedMs: number,
): Promise<PicoDiagnosticResult> =>
  invokeCommandValidated<PicoDiagnosticResult>(
    'pico_parse_diagnostic_output',
    picoDiagnosticResultSchema,
    {
      commandId,
      rawCommand,
      rawOutput,
      elapsedMs,
    },
  );

export const runPicoFirstContactBackup = (portName: string): Promise<FirstContactBackupResult> =>
  invokeCommandValidated<FirstContactBackupResult>(
    'pico_first_contact_backup',
    firstContactBackupResultSchema,
    { portName },
  );

export const runPicoInCircuitErase = (
  portName: string,
  nonceId?: string,
): Promise<InCircuitNvramEraseResult> =>
  invokeCommandValidated<InCircuitNvramEraseResult>(
    'pico_inject_ram_loader',
    inCircuitNvramEraseResultSchema,
    {
      portName,
      ...(nonceId ? { nonceId } : {}),
    },
  );

export const getGdbBridgeStatus = (): Promise<GdbBridgeStatus> =>
  invokeCommandValidated<GdbBridgeStatus>('get_gdb_bridge_status_command', gdbBridgeStatusSchema);

export async function getGdbBridgeRunningStatus(): Promise<boolean> {
  try {
    const status = await getGdbBridgeStatus();
    return Boolean(status?.running);
  } catch {
    return false;
  }
}

export const getAm34Registers = (): Promise<Am34RegisterState> =>
  invokeCommandValidated<Am34RegisterState>('get_am34_registers_command', am34RegisterStateSchema);

export const getGdbTelemetry = (): Promise<GdbPacketTelemetryEvent[]> =>
  invokeCommandValidated<GdbPacketTelemetryEvent[]>(
    'get_gdb_telemetry_command',
    gdbPacketTelemetryListSchema,
  );

export const startGdbBridge = (
  listenAddr: string,
  portName?: string,
  nonceId?: string,
): Promise<GdbBridgeStatus> =>
  invokeCommandValidated<GdbBridgeStatus>('start_gdb_bridge_command', gdbBridgeStatusSchema, {
    portName: portName || undefined,
    listenAddr,
    ...(nonceId ? { nonceId } : {}),
  });

export const stopGdbBridge = (): Promise<GdbBridgeStatus> =>
  invokeCommandValidated<GdbBridgeStatus>('stop_gdb_bridge_command', gdbBridgeStatusSchema);

export const launchExternalTool = (tool: ExternalToolId): Promise<string> =>
  invokeCommandValidated<string>('launch_external_tool_command', stringSchema, { tool });

export const getSc0BridgeStatus = (): Promise<Sc0BridgeStatus> =>
  invokeCommandValidated<Sc0BridgeStatus>('pico_get_bridge_status', sc0BridgeStatusSchema);

export const startSc0Bridge = (
  portName: string,
  baudRate: number,
  bootMode: string,
  nonceId?: string,
): Promise<Sc0BridgeStatus> =>
  invokeCommandValidated<Sc0BridgeStatus>('pico_start_sc0_bridge', sc0BridgeStatusSchema, {
    portName,
    baudRate,
    bootMode,
    ...(nonceId ? { nonceId } : {}),
  });

export const stopSc0Bridge = (): Promise<Sc0BridgeStatus> =>
  invokeCommandValidated<Sc0BridgeStatus>('pico_stop_sc0_bridge', sc0BridgeStatusSchema);

export const sendSc0BridgeInput = (inputMode: Sc0BridgeInputMode, payload: string): Promise<number> =>
  invokeCommandValidated<number>('pico_send_bridge_input', finiteNumberSchema, {
    inputMode,
    payload,
  });

export const emitPicoTelemetry = (status: PicoDeviceStatus): void =>
  emitLocalEvent('pico://telemetry', status);

export const subscribePicoTelemetry = (handler: (status: PicoDeviceStatus) => void) =>
  listenEvent('pico://telemetry', handler);

export const subscribePicoDiagnosticResult = (handler: (diag: PicoDiagnosticResult) => void) =>
  listenEvent('pico://diagnostic-result', handler);

export const subscribePicoPortsChanged = (handler: (ports: string[]) => void) =>
  listenEvent('pico://ports-changed', handler);

export const subscribePicoNvramLiveCapture = (handler: (evt: LiveNvramCaptureEvent) => void) =>
  listenEvent('pico://nvram-live-capture', handler);

export const subscribePicoSerialLog = (handler: (evt: ReactiveSerialEvent) => void) =>
  listenEvent('pico://serial-log', handler);

export const subscribePicoBridgeData = (handler: (chunk: Sc0BridgeDataEvent) => void) =>
  listenEvent('pico://bridge-data', handler);
