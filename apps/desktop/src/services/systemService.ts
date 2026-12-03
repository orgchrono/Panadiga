/**
 * @file services/systemService.ts
 * @brief Domain RPC & workbench pipeline event adapter for System, Manuals, RAG, Docs, and Hex Inspector.
 */

import type {
  Am34BootLogReport,
  EngineeringDocEntry,
  HardwareSsotSpec,
  HexDumpRow,
  LauncherInstallReport,
  LiveNvramCaptureEvent,
  ManualSearchResult,
  PicoDeviceStatus,
  RagQueryResult,
  ServiceManualCatalogItem,
  SystemOverview,
} from '@/models';
import { emitLocalEvent, invokeCommandValidated, listenEvent } from './ipc';
import {
  am34BootLogReportSchema,
  engineeringDocListSchema,
  hardwareSsotSpecSchema,
  hexDumpRowListSchema,
  launcherInstallReportSchema,
  manualSearchResultListSchema,
  ragQueryResultSchema,
  serviceManualCatalogListSchema,
  stringSchema,
  systemOverviewSchema,
} from './ipcSchemas';

export const fetchSystemOverview = (): Promise<SystemOverview> =>
  invokeCommandValidated<SystemOverview>('get_system_overview', systemOverviewSchema);

export const fetchHardwareSsotSpec = (): Promise<HardwareSsotSpec> =>
  invokeCommandValidated<HardwareSsotSpec>('get_hardware_ssot_spec', hardwareSsotSpecSchema);

export const listServiceManuals = (): Promise<ServiceManualCatalogItem[]> =>
  invokeCommandValidated<ServiceManualCatalogItem[]>(
    'list_service_manuals',
    serviceManualCatalogListSchema,
  );

export const searchServiceManuals = (query: string): Promise<ManualSearchResult[]> =>
  invokeCommandValidated<ManualSearchResult[]>('search_manuals', manualSearchResultListSchema, {
    query,
  });

export const queryRagEngine = (query: string): Promise<RagQueryResult> =>
  invokeCommandValidated<RagQueryResult>('query_rag_engine', ragQueryResultSchema, { query });

export const listEngineeringDocs = (): Promise<EngineeringDocEntry[]> =>
  invokeCommandValidated<EngineeringDocEntry[]>('list_engineering_docs', engineeringDocListSchema);

export const readEngineeringDoc = (relativePath: string): Promise<string> =>
  invokeCommandValidated<string>('read_engineering_doc', stringSchema, { relativePath });

export const decodeEngineeringLog = (relativePath: string): Promise<Am34BootLogReport> =>
  invokeCommandValidated<Am34BootLogReport>('decode_engineering_log', am34BootLogReportSchema, {
    relativePath,
  });

export const readHexDump = (
  offset: number,
  count: number,
  filePath?: string,
): Promise<HexDumpRow[]> => {
  const trimmed = filePath?.trim();
  return invokeCommandValidated<HexDumpRow[]>('read_hex_dump', hexDumpRowListSchema, {
    offset,
    count,
    ...(trimmed ? { filePath: trimmed } : {}),
  });
};

export const installDesktopShortcut = (
  createDesktopShortcut = true,
): Promise<LauncherInstallReport> =>
  invokeCommandValidated<LauncherInstallReport>(
    'install_desktop_shortcut',
    launcherInstallReportSchema,
    { createDesktopShortcut },
  );

export interface WorkbenchPipelineListeners {
  readonly onTelemetry: (status: PicoDeviceStatus) => void;
  readonly onNvramLiveCapture: (evt: LiveNvramCaptureEvent) => void;
  readonly onNvramCleaned: (cleaned: boolean) => void;
  readonly onHddInspected: (inspected: boolean) => void;
  readonly onUnbrickCompleted: (completed: boolean) => void;
}

/** Binds all reactive pipeline state events cleanly for WorkbenchModeProvider. */
export async function subscribeWorkbenchPipelineEvents(
  listeners: WorkbenchPipelineListeners,
): Promise<() => void> {
  const unsubs = await Promise.all([
    listenEvent('pico://telemetry', listeners.onTelemetry),
    listenEvent('pico://nvram-live-capture', listeners.onNvramLiveCapture),
    listenEvent('nvram://cleaned', listeners.onNvramCleaned),
    listenEvent('hdd://inspected', listeners.onHddInspected),
    listenEvent('unbrick://completed', listeners.onUnbrickCompleted),
  ]);
  return () => unsubs.forEach(fn => fn());
}

export const emitNvramCleanedEvent = (cleaned: boolean): void =>
  emitLocalEvent('nvram://cleaned', cleaned);

export const emitHddInspectedEvent = (inspected: boolean): void =>
  emitLocalEvent('hdd://inspected', inspected);

export const emitUnbrickCompletedEvent = (completed: boolean): void =>
  emitLocalEvent('unbrick://completed', completed);
