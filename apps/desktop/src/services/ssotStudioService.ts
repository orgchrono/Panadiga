/**
 * @file services/ssotStudioService.ts
 * @brief Typed Tauri 2 IPC client & RGB565 palette converter for DigaOS Visual SSOT Schema Studio.
 */

import type { DigaOsConfigSpec } from '@/models/generated/digaos';
import { rgb565ToCssHex } from '@/utils/formatters';
import { mintOperationNonceId } from './benchStreamService';
import { invokeCommand } from './ipc';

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
}

export interface SsotStudioSaveResult {
  readonly saved: boolean;
  readonly contractHash: number;
  readonly contractHashHex: string;
  readonly updatedPaths: readonly string[];
  readonly message: string;
}

export const fetchSsotStudioBundle = (): Promise<SsotStudioBundle> =>
  invokeCommand<SsotStudioBundle>('ssot_studio_get_bundle');

export const validateSsotCustomConfig = (
  configJson: string,
): Promise<SsotStudioValidationResult> =>
  invokeCommand<SsotStudioValidationResult>('ssot_studio_validate_config', { configJson });

export async function saveSsotCustomConfig(
  configJson: string,
  contractHashHex: string,
  nonceId?: string,
): Promise<SsotStudioSaveResult> {
  const resolvedNonce = await mintOperationNonceId(
    'ram_probe',
    'digaos_ssot',
    contractHashHex,
    nonceId,
  );
  return invokeCommand<SsotStudioSaveResult>('ssot_studio_save_custom_config', {
    configJson,
    ...(resolvedNonce ? { nonceId: resolvedNonce } : {}),
  });
}
