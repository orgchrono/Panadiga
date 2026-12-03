/**
 * @file services/ssotStudioService.ts
 * @brief Typed Tauri 2 IPC client & RGB565 palette converter for DigaOS Visual SSOT Schema Studio.
 */

import type { DigaOsConfigSpec } from '@/models/generated/digaos';
import { rgb565ToCssHex } from '@/utils/formatters';
import { invokeCommandValidated } from './ipc';
import {
  ssotStudioBundleSchema,
  ssotStudioSaveSchema,
  ssotStudioValidationSchema,
} from './ipcSchemas';

export { rgb565ToCssHex };

export interface SsotStudioBundle {
  readonly contractHash: number;
  readonly contractHashHex: string;
  readonly config: DigaOsConfigSpec;
  readonly rawJson: string;
  readonly configPath: string;
}

export interface SsotStudioValidationResult {
  readonly valid: boolean;
  readonly errors: readonly string[];
  readonly contractHash: number;
  readonly contractHashHex: string;
  readonly payloadSha256: string;
}

export interface SsotStudioSaveResult {
  readonly saved: boolean;
  readonly contractHash: number;
  readonly contractHashHex: string;
  readonly updatedPaths: readonly string[];
  readonly message: string;
}

export const fetchSsotStudioBundle = (): Promise<SsotStudioBundle> =>
  invokeCommandValidated<SsotStudioBundle>('ssot_studio_get_bundle', ssotStudioBundleSchema);

export const validateSsotCustomConfig = (
  configJson: string,
): Promise<SsotStudioValidationResult> =>
  invokeCommandValidated<SsotStudioValidationResult>(
    'ssot_studio_validate_config',
    ssotStudioValidationSchema,
    { configJson },
  );

export function saveSsotCustomConfig(
  configJson: string,
  nonceId?: string,
): Promise<SsotStudioSaveResult> {
  return invokeCommandValidated<SsotStudioSaveResult>(
    'ssot_studio_save_custom_config',
    ssotStudioSaveSchema,
    {
      configJson,
      ...(nonceId ? { nonceId } : {}),
    },
  );
}
