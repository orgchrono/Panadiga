/**
 * @file store/runtimeSettingsBridge.ts
 * @brief Store-backed RuntimeSettings snapshot accessor for non-context ViewModels & unit tests.
 */

import type { RuntimeSettings } from '@/models';
import { store as defaultStore, type AppStore } from './index';

export function getRuntimeSettingsSnapshot(targetStore: AppStore = defaultStore): RuntimeSettings {
  return targetStore.getState().workbench.runtimeSettings;
}
