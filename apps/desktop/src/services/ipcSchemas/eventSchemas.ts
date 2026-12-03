import { z } from 'zod';
import type {
  BgoRepairProgressEvent,
  DvdBurnProgressEvent,
  HddFlashProgressEvent,
  LiveNvramCaptureEvent,
  NorDumpProgressEvent,
  NvramCleanProgressEvent,
  PicoDeviceStatus,
  PicoDiagnosticResult,
  PicoProbeDavisIdeResponse,
  ReactiveSerialEvent,
  Sc0BridgeDataEvent,
  SdFlashProgressEvent,
} from '@/models';
import type { BenchEventEnvelope } from '@/models/generated/ssot';
import { booleanSchema, objectContractSchema, stringListSchema } from './helpers';
import {
  liveNvramCaptureEventSchema,
  picoDeviceStatusSchema,
  picoDiagnosticResultSchema,
  reactiveSerialEventSchema,
  sc0BridgeDataEventSchema,
} from './picoSchemas';
import { benchEventEnvelopeSchema } from './benchStudioIrSchemas';
import { picoProbeDavisIdeResponseSchema } from './vaultPipelineSchemas';

export interface PanadigaEventMap {
  readonly 'unbrick://completed': boolean;
  readonly 'nvram://cleaned': boolean;
  readonly 'nvram://clean-progress': NvramCleanProgressEvent;
  readonly 'hdd://inspected': boolean;
  readonly 'hdd://flash-progress': HddFlashProgressEvent;
  readonly 'sd://flash-progress': SdFlashProgressEvent;
  readonly 'dvd://burn-progress': DvdBurnProgressEvent;
  readonly 'nor://dump-progress': NorDumpProgressEvent;
  readonly 'bgo://repair-progress': BgoRepairProgressEvent;
  readonly 'davis://probe-result': PicoProbeDavisIdeResponse;
  readonly 'pico://telemetry': PicoDeviceStatus;
  readonly 'panadiga://bench-event': BenchEventEnvelope;
  readonly 'pico://nvram-live-capture': LiveNvramCaptureEvent;
  readonly 'pico://diagnostic-result': PicoDiagnosticResult;
  readonly 'pico://bridge-data': Sc0BridgeDataEvent;
  readonly 'pico://serial-log': ReactiveSerialEvent;
  readonly 'pico://ports-changed': string[];
}

type EventSchemaMap = {
  readonly [K in keyof PanadigaEventMap]: z.ZodType<PanadigaEventMap[K]>;
};

const hddFlashProgressSchema = objectContractSchema<HddFlashProgressEvent>({
  devicePath: 'string',
  stage: 'string',
  bytesDone: 'number',
  bytesTotal: 'number',
  detail: 'string',
});

const sdFlashProgressSchema = objectContractSchema<SdFlashProgressEvent>({
  target: 'string',
  stage: 'string',
  bytesDone: 'number',
  bytesTotal: 'number',
  detail: 'string',
});

const dvdBurnProgressSchema = objectContractSchema<DvdBurnProgressEvent>({
  target: 'string',
  stage: 'string',
  percent: 'number',
  detail: 'string',
});

const norDumpProgressSchema = objectContractSchema<NorDumpProgressEvent>({
  port: 'string',
  stage: 'string',
  current: 'number',
  total: 'number',
});

const bgoRepairProgressSchema = objectContractSchema<BgoRepairProgressEvent>({
  stage: 'string',
  current: 'number',
  total: 'number',
  detail: 'string',
});

const nvramCleanProgressSchema = objectContractSchema<NvramCleanProgressEvent>({
  port: 'string',
  stage: 'string',
  current: 'number',
  total: 'number',
  detail: 'string',
});

export const EVENT_PAYLOAD_SCHEMAS: EventSchemaMap = {
  'unbrick://completed': booleanSchema,
  'nvram://cleaned': booleanSchema,
  'nvram://clean-progress': nvramCleanProgressSchema,
  'hdd://inspected': booleanSchema,
  'hdd://flash-progress': hddFlashProgressSchema,
  'sd://flash-progress': sdFlashProgressSchema,
  'dvd://burn-progress': dvdBurnProgressSchema,
  'nor://dump-progress': norDumpProgressSchema,
  'bgo://repair-progress': bgoRepairProgressSchema,
  'davis://probe-result': picoProbeDavisIdeResponseSchema,
  'pico://telemetry': picoDeviceStatusSchema,
  'panadiga://bench-event': benchEventEnvelopeSchema,
  'pico://nvram-live-capture': liveNvramCaptureEventSchema,
  'pico://diagnostic-result': picoDiagnosticResultSchema,
  'pico://bridge-data': sc0BridgeDataEventSchema,
  'pico://serial-log': reactiveSerialEventSchema,
  'pico://ports-changed': stringListSchema,
};

export function parseEventPayload<K extends keyof PanadigaEventMap>(
  eventName: K,
  rawPayload: unknown,
): { readonly success: true; readonly data: PanadigaEventMap[K] } | { readonly success: false; readonly detail: string } {
  const schema = EVENT_PAYLOAD_SCHEMAS[eventName];
  const parsed = schema.safeParse(rawPayload);
  if (!parsed.success) {
    return { success: false, detail: parsed.error.issues[0]?.message ?? 'SCHEMA_MISMATCH' };
  }
  return { success: true, data: parsed.data };
}
