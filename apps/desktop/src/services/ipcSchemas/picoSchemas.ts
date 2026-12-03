import { z } from 'zod';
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
  PicoDiagnosticResult,
  PicoDeviceStatus,
  ReactiveSerialEvent,
  Sc0BridgeDataEvent,
  Sc0BridgeStatus,
} from '@/models';
import {
  booleanSchema,
  finiteNumberSchema,
  numberListSchema,
  nvramCleanReportSchema,
  optionalNullish,
  stringListSchema,
  stringSchema,
} from './helpers';

const BREAKIN_MODE_THREE = 3;

const coldBreakinModeSchema: z.ZodType<ColdBreakinMode> = z.union([
  z.literal(0),
  z.literal(1),
  z.literal(2),
  z.literal(BREAKIN_MODE_THREE),
]);

const ocdCoreStateSchema = z.enum(['HALTED', 'RUNNING', 'RESET', 'UNKNOWN', 'DISCONNECTED']);
const logSourceSchema = z.enum(['HOST', 'PICO', 'TARGET']);
const logLevelSchema = z.enum(['info', 'warn', 'error', 'success', 'tx', 'rx']);

export const picoDeviceStatusSchema: z.ZodType<PicoDeviceStatus> = z.object({
  connected: booleanSchema,
  port: stringSchema,
  baudRate: finiteNumberSchema,
  vdd_volts: finiteNumberSchema,
  target_powered: booleanSchema,
  breakin_mode: coldBreakinModeSchema,
  core_state: ocdCoreStateSchema,
  bus_freq_hz: finiteNumberSchema,
  firmware_version: stringSchema,
  ssot_contract_hash: optionalNullish(stringSchema),
  chip_id: stringSchema,
  total_probes: finiteNumberSchema,
  hits_detected: finiteNumberSchema,
  open_bus_high: finiteNumberSchema,
  open_bus_low: finiteNumberSchema,
  ram_loader_injected: booleanSchema,
  last_keepalive: stringSchema,
  nsw5v_high: optionalNullish(booleanSchema),
  fault_latch: optionalNullish(booleanSchema),
  dropouts: optionalNullish(finiteNumberSchema),
  wdt_active: optionalNullish(booleanSchema),
  wdt_timeout_ms: optionalNullish(finiteNumberSchema),
  wdt_recoveries: optionalNullish(finiteNumberSchema),
  wdt_reboot_src: optionalNullish(stringSchema),
  wdt_fault_stage: optionalNullish(stringSchema),
  wdt_last_cmd: optionalNullish(stringSchema),
});

export const digaModelProfileListSchema: z.ZodType<DigaModelProfile[]> = z.array(
  z.object({
    model_id: stringSchema,
    series: stringSchema,
    flash_size_mb: finiteNumberSchema,
    flash_size_bytes: finiteNumberSchema,
    nvram_base_hex: stringSchema,
    sector_geometry: stringSchema,
    soc_name: stringSchema,
  }),
);

export const liveNvramCaptureEventSchema: z.ZodType<LiveNvramCaptureEvent> = z.object({
  source: stringSchema,
  port: stringSchema,
  base_bus_address: stringSchema,
  captured_bytes: finiteNumberSchema,
  captured_at: stringSchema,
  report: nvramCleanReportSchema,
});

export const picoConnectTestResultSchema = z.object({
  connected: booleanSchema,
  port_name: stringSchema,
  baud_rate: finiteNumberSchema,
  vdd_voltage: finiteNumberSchema,
  target_powered: booleanSchema,
  firmware_banner: stringSchema,
  message: stringSchema,
  nsw5v_high: optionalNullish(booleanSchema),
  fault_latch: optionalNullish(booleanSchema),
  dropouts: optionalNullish(finiteNumberSchema),
});

const bootClassSummarySchema = z.object({
  verdict: stringSchema,
  build: stringSchema,
  hdd_autoboot: booleanSchema,
  avout_ok: booleanSchema,
  vmute0: booleanSchema,
  ntsc: booleanSchema,
  rsv_ok: booleanSchema,
  hdd_fail: finiteNumberSchema,
  bgo_err: finiteNumberSchema,
  fpc_err: finiteNumberSchema,
  fpc_to: finiteNumberSchema,
  iic_err: finiteNumberSchema,
  odd_err: finiteNumberSchema,
  op7f_cnt: finiteNumberSchema,
  op7f: stringListSchema,
});

export const picoDiagnosticResultSchema: z.ZodType<PicoDiagnosticResult> = z.object({
  command_id: stringSchema,
  raw_command: stringSchema,
  success: booleanSchema,
  elapsed_ms: finiteNumberSchema,
  summary: stringSchema,
  raw_output: stringSchema,
  vdd_volts: finiteNumberSchema.nullish(),
  detected_flash_mb: finiteNumberSchema.nullish(),
  xreset_rise_us: stringSchema.nullish(),
  pincheck_rows: z.array(
    z.object({
      pin_label: stringSchema,
      hiz: stringSchema,
      pull_down: stringSchema,
      pull_up: stringSchema,
      state: stringSchema,
    }),
  ),
  transition_rows: z.array(
    z.object({
      signal: stringSchema,
      gpio: stringSchema,
      final_level: finiteNumberSchema.nullish(),
      transitions: finiteNumberSchema,
    }),
  ),
  dump_rows: z.array(
    z.object({
      address: stringSchema,
      words: stringListSchema,
      ascii: stringSchema,
    }),
  ),
  captured_bytes: finiteNumberSchema.nullish(),
  findings: optionalNullish(
    z.array(
      z.object({
        code: stringSchema,
        severity: z.enum(['info', 'warning', 'error']),
        summary: stringSchema,
        detail: stringSchema,
      }),
    ),
  ),
  protocol_code: stringSchema.nullish(),
  protocol_elapsed_us: finiteNumberSchema.nullish(),
  ident_model: stringSchema.nullish(),
  ident_flash: stringSchema.nullish(),
  ident_loader: stringSchema.nullish(),
  progress_steps: optionalNullish(stringListSchema),
  wire_events: optionalNullish(stringListSchema),
  boot_class: bootClassSummarySchema.nullish(),
});

export const firstContactBackupResultSchema: z.ZodType<FirstContactBackupResult> = z.object({
  success: booleanSchema,
  detected_model: stringSchema,
  nvram_bytes: finiteNumberSchema,
  nvram_sha256: stringSchema,
  double_read_verified: booleanSchema,
  sram_bytes: finiteNumberSchema,
  ipl_bytes: finiteNumberSchema,
  log_lines: stringListSchema,
});

export const inCircuitNvramEraseResultSchema: z.ZodType<InCircuitNvramEraseResult> = z.object({
  success: booleanSchema,
  elapsed_ms: finiteNumberSchema,
  voltage_before: finiteNumberSchema,
  voltage_after: finiteNumberSchema,
  ram_loader_addr: stringSchema,
  bytes_erased: finiteNumberSchema,
  verification_sha256: stringSchema,
  log_lines: stringListSchema,
});

export const gdbBridgeStatusSchema: z.ZodType<GdbBridgeStatus> = z.object({
  running: booleanSchema,
  port_name: stringSchema,
  listen_addr: stringSchema,
  connected_clients: finiteNumberSchema,
  last_event: stringSchema,
});

const regQuadTupleSchema = z.tuple([
  finiteNumberSchema,
  finiteNumberSchema,
  finiteNumberSchema,
  finiteNumberSchema,
]);

export const am34RegisterStateSchema: z.ZodType<Am34RegisterState> = z.object({
  d: regQuadTupleSchema,
  a: regQuadTupleSchema,
  mdr: finiteNumberSchema,
  psw: finiteNumberSchema,
  pc: finiteNumberSchema,
  sp: finiteNumberSchema,
  is_halted: booleanSchema,
});

export const gdbPacketTelemetryListSchema: z.ZodType<GdbPacketTelemetryEvent[]> = z.array(
  z.object({
    timestamp_ms: finiteNumberSchema,
    direction: stringSchema,
    command_type: stringSchema,
    raw_packet: stringSchema,
    checksum_valid: booleanSchema,
  }),
);

export const flashReportSchema: z.ZodType<FlashReport> = z.object({
  success: booleanSchema,
  target_drive: stringSchema,
  board_family: stringSchema,
  uf2_size_bytes: finiteNumberSchema,
  blocks_written: finiteNumberSchema,
  sha256_hash: stringSchema,
  message: stringSchema,
});

export const sc0BridgeStatusSchema: z.ZodType<Sc0BridgeStatus> = z.object({
  running: booleanSchema,
  port_name: stringSchema,
  baud_rate: finiteNumberSchema,
  boot_mode: stringSchema,
  bytes_rx: finiteNumberSchema,
  bytes_tx: finiteNumberSchema,
  last_event: stringSchema,
});

export const reactiveSerialEventSchema: z.ZodType<ReactiveSerialEvent> = z.object({
  id: stringSchema,
  timestamp: stringSchema,
  source: logSourceSchema,
  level: logLevelSchema,
  message: stringSchema,
});

export const sc0BridgeDataEventSchema: z.ZodType<Sc0BridgeDataEvent> = z.object({
  stream: z.enum(['rx', 'tx', 'sys']),
  text: stringSchema,
  hex: stringSchema,
  bytes: numberListSchema,
  timestamp: stringSchema,
});
