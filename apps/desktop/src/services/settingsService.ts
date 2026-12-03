/**
 * @file services/settingsService.ts
 * @brief Tauri IPC adapter for canonical Rust RuntimeSettings persistence and Pino->tracing telemetry bridge.
 */

import { DEFAULT_RUNTIME_SETTINGS } from '@/constants';
import { translate } from '@/i18n/useTranslation';
import type { RuntimeSettings } from '@/models';
import { logger } from '@/utils/logger';
import { parseRuntimeSettings, runtimeSettingsSchema } from '@/utils/runtimeSettingsSchema';
import { invokeCommandValidated, isTauriEnvironment } from './ipc';
import { unknownSchema } from './ipcSchemas';

export async function fetchRuntimeSettings(): Promise<RuntimeSettings> {
  const raw = await invokeCommandValidated<unknown>('get_runtime_settings', unknownSchema);
  return parseRuntimeSettings(raw);
}

export async function persistRuntimeSettings(settings: RuntimeSettings): Promise<RuntimeSettings> {
  const parsed = runtimeSettingsSchema.safeParse(settings);
  if (!parsed.success) {
    throw new Error(translate('settings.runtime.validationFailed'));
  }
  const saved = await invokeCommandValidated<unknown>('save_runtime_settings', unknownSchema, {
    settings: parsed.data,
  });
  return parseRuntimeSettings(saved);
}

export async function resetRuntimeSettingsOnBackend(): Promise<RuntimeSettings> {
  const reset = await invokeCommandValidated<unknown>('reset_runtime_settings', unknownSchema);
  return parseRuntimeSettings(reset) ?? DEFAULT_RUNTIME_SETTINGS;
}

export function isRustSettingsBacked(): boolean {
  return isTauriEnvironment();
}

/**
 * Installs a lightweight telemetry forwarder pushing Pino UI log events into Rust `tracing` + OTel.
 */
export function installRustTelemetryBridge(): () => void {
  if (!isTauriEnvironment()) {
    return () => {};
  }
  return logger.addSink((entry) => {
    void invokeCommandValidated('log_frontend_event', unknownSchema, {
      severity: entry.severity,
      subsystem: entry.subsystem,
      message: entry.message,
      details: entry.details === undefined ? null : JSON.stringify(entry.details),
    }).catch(() => {
      // Telemetry transport errors must never disrupt UI state
    });
  });
}
