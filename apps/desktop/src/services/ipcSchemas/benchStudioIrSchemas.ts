import { z } from 'zod';
import type { DigaOsConfigSpec } from '@/models/generated/digaos';
import type {
  BenchEventEnvelope,
  BenchOpKind,
  BenchSnapshot,
  BenchState,
  OperationNonceChallenge,
} from '@/models/generated/ssot';
import type {
  DynamicKeymapProfile,
  IrCatalogStats,
  IrPreparedSignal,
  PanasonicCatalogCodeset,
  PanasonicCatalogSummary,
  VerifiedIrMacro,
} from '@/models/ir';
import {
  arrayContractSchema,
  booleanSchema,
  finiteNumberSchema,
  numberListSchema,
  objectContractSchema,
  stringListSchema,
  stringSchema,
} from './helpers';

const benchOpKindSchema: z.ZodType<BenchOpKind> = z.enum([
  'nor_dump',
  'nor_write',
  'sd_kit_build',
  'boottrace',
  'ram_probe',
  'vault_ingest',
  'profile_promote',
]);

const benchStateSchema: z.ZodType<BenchState> = z.discriminatedUnion('kind', [
  z.object({ kind: z.literal('disconnected') }),
  z.object({ kind: z.literal('idle'), port: stringSchema, fw_contract_hash: stringSchema }),
  z.object({ kind: z.literal('busy'), op_id: stringSchema, op_kind: benchOpKindSchema }),
  z.object({ kind: z.literal('fault'), code: stringSchema, message: stringSchema }),
]);

const telemetrySampleShape = {
  ts_ms: finiteNumberSchema,
  vdd_mv: finiteNumberSchema,
  nsw5v_high: booleanSchema,
  jig_asserted: booleanSchema,
  uart_rx_bytes: finiteNumberSchema,
};

const opProgressShape = {
  op_id: stringSchema,
  phase: stringSchema,
  done_units: finiteNumberSchema,
  total_units: finiteNumberSchema,
};

const incompleteOpShape = {
  op_id: stringSchema,
  op_kind: benchOpKindSchema,
  target: stringSchema,
  started_ts_ms: finiteNumberSchema,
};

export const operationNonceChallengeSchema: z.ZodType<OperationNonceChallenge> = z.object({
  nonce_id: stringSchema,
  op_kind: benchOpKindSchema,
  target: stringSchema,
  input_sha256: stringSchema,
  ssot_contract_hash: stringSchema,
  issued_at_ms: finiteNumberSchema,
  expires_at_ms: finiteNumberSchema,
});

export const benchEventEnvelopeSchema: z.ZodType<BenchEventEnvelope> = z.object({
  seq: finiteNumberSchema,
  ts_ms: finiteNumberSchema,
  payload: z.discriminatedUnion('kind', [
    z.object({ kind: z.literal('state_changed'), state: benchStateSchema }),
    z.object({ kind: z.literal('telemetry'), ...telemetrySampleShape }),
    z.object({ kind: z.literal('op_progress'), ...opProgressShape }),
    z.object({
      kind: z.literal('log_batch'),
      stream: z.enum(['uart0', 'pico_diag', 'host_core']),
      lines: z.array(z.object({ ts_ms: finiteNumberSchema, text: stringSchema })),
      dropped_lines: finiteNumberSchema,
    }),
    z.object({
      kind: z.literal('journal_alert'),
      alert: z.discriminatedUnion('kind', [
        z.object({
          kind: z.literal('truncated_tail_quarantined'),
          backup_file: stringSchema,
          bytes: finiteNumberSchema,
        }),
        z.object({ kind: z.literal('incomplete_op_detected'), ...incompleteOpShape }),
      ]),
    }),
  ]),
});

export const benchSnapshotSchema: z.ZodType<BenchSnapshot> = z.object({
  seq: finiteNumberSchema,
  ssot_contract_hash: stringSchema,
  state: benchStateSchema,
  latest_telemetry: z.object(telemetrySampleShape).nullable(),
  active_progress: z.object(opProgressShape).nullable(),
  incomplete_op: z.object(incompleteOpShape).nullable(),
});

export const ssotStudioBundleSchema = z.object({
  contractHash: finiteNumberSchema,
  contractHashHex: stringSchema,
  config: objectContractSchema<DigaOsConfigSpec>({
    prompt: 'string',
    menus: 'array',
    themes: 'array',
    power_profiles: 'array',
    soc_targets: 'array',
  }),
  rawJson: stringSchema,
  configPath: stringSchema,
});

export const ssotStudioValidationSchema = z.object({
  valid: booleanSchema,
  errors: stringListSchema,
  contractHash: finiteNumberSchema,
  contractHashHex: stringSchema,
  payloadSha256: stringSchema,
});

export const ssotStudioSaveSchema = z.object({
  saved: booleanSchema,
  contractHash: finiteNumberSchema,
  contractHashHex: stringSchema,
  updatedPaths: stringListSchema,
  message: stringSchema,
});

export const irCatalogStatsSchema: z.ZodType<IrCatalogStats> = z.object({
  codeset_count: finiteNumberSchema,
  command_count: finiteNumberSchema,
});

export const irCatalogSummaryListSchema = arrayContractSchema<PanasonicCatalogSummary>({
  id: 'string',
  category: 'string',
  primary_name: 'string',
  models: 'array',
  command_count: 'number',
});

export const irDynamicProfileSchema = objectContractSchema<DynamicKeymapProfile>({
  id: 'string',
  name: 'string',
  source_codeset_id: 'string',
  category: 'string',
  keys: 'array',
  is_user_modified: 'boolean',
});

export const irAssembleCodesetSchema: z.ZodType<{
  codeset: PanasonicCatalogCodeset;
  profile: DynamicKeymapProfile;
}> = z.object({
  codeset: objectContractSchema<PanasonicCatalogCodeset>({
    id: 'string',
    category: 'string',
    models: 'array',
    commands: 'array',
  }),
  profile: irDynamicProfileSchema,
});

export const irPreparedSignalSchema: z.ZodType<IrPreparedSignal> = z.object({
  carrier_hz: finiteNumberSchema,
  pattern_us: numberListSchema,
  encoded_pattern: numberListSchema,
  sysfs_payload: stringSchema,
  expects_cycles_in_sysfs: booleanSchema,
  recommended_unit: z.enum(['MICROSECONDS', 'CARRIER_CYCLES', 'PERIOD_SCALED']),
  effective_unit: z.enum(['MICROSECONDS', 'CARRIER_CYCLES', 'PERIOD_SCALED']),
  wire_hex: stringSchema,
  pronto_hex: stringSchema,
});

export const irVerifiedMacroListSchema = arrayContractSchema<VerifiedIrMacro>({
  id: 'string',
  title_pt: 'string',
  title_en: 'string',
  description_pt: 'string',
  description_en: 'string',
  risk: 'string',
  verification_source: 'string',
  steps: 'array',
});
