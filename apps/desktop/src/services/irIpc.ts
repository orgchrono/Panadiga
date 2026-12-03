import type {
  DynamicKeymapProfile,
  IrCatalogStats,
  IrDeviceInfo,
  IrFrequencyRange,
  IrPreparedSignal,
  IrTimingOverride,
  KeyProtocol,
  PanasonicCatalogCodeset,
  PanasonicCatalogSummary,
  PanasonicCategory,
  RemoteUnitSet,
  VerifiedIrMacro,
} from '@/models/ir';
import { invokeCommandValidated } from './ipc';
import {
  irAssembleCodesetSchema,
  irCatalogStatsSchema,
  irCatalogSummaryListSchema,
  irDynamicProfileSchema,
  irPreparedSignalSchema,
  irVerifiedMacroListSchema,
  stringSchema,
} from './ipcSchemas';

export async function irCatalogStats(): Promise<IrCatalogStats> {
  return invokeCommandValidated<IrCatalogStats>('ir_catalog_stats', irCatalogStatsSchema);
}

export async function irSearchCatalog(
  query: string,
  category: PanasonicCategory,
  limit = 60,
): Promise<PanasonicCatalogSummary[]> {
  return invokeCommandValidated<PanasonicCatalogSummary[]>(
    'ir_search_catalog',
    irCatalogSummaryListSchema,
    {
      query,
      category,
      limit,
    },
  );
}

export async function irAssembleCodeset(
  codesetId: string,
): Promise<{ codeset: PanasonicCatalogCodeset; profile: DynamicKeymapProfile }> {
  return invokeCommandValidated<{ codeset: PanasonicCatalogCodeset; profile: DynamicKeymapProfile }>(
    'ir_assemble_codeset',
    irAssembleCodesetSchema,
    { codesetId },
  );
}

export async function irImportProfile(
  format: 'irplus' | 'flipper',
  content: string,
  fallbackName?: string,
): Promise<DynamicKeymapProfile> {
  return invokeCommandValidated<DynamicKeymapProfile>('ir_import_profile', irDynamicProfileSchema, {
    format,
    content,
    fallbackName: fallbackName ?? null,
  });
}

export async function irExportIrplus(profile: DynamicKeymapProfile): Promise<string> {
  return invokeCommandValidated<string>('ir_export_irplus', stringSchema, { profile });
}

export async function irPrepareTransmission(params: {
  protocol: KeyProtocol;
  device: number;
  subdevice: number;
  obc: number;
  respectRemoteMode: boolean;
  remoteUnit: RemoteUnitSet;
  prontoHex?: string | null;
  ranges: IrFrequencyRange[];
  deviceInfo: IrDeviceInfo;
  hasSecIrNode: boolean;
  hasFpgaNode: boolean;
  unitOverride: IrTimingOverride;
}): Promise<IrPreparedSignal> {
  return invokeCommandValidated<IrPreparedSignal>(
    'ir_prepare_transmission',
    irPreparedSignalSchema,
    { request: params },
  );
}

export async function irGetVerifiedMacros(): Promise<VerifiedIrMacro[]> {
  return invokeCommandValidated<VerifiedIrMacro[]>(
    'ir_get_verified_macros',
    irVerifiedMacroListSchema,
  );
}
