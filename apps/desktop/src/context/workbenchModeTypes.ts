/**
 * @file context/workbenchModeTypes.ts
 * @brief Context contract types for Workbench Mode, Accessibility, and Dock state.
 */

import type { RuntimeSettings } from '@/models';
import type {
  AccessibilitySettings,
  FontScaleMode,
  PipelineProgressState,
  WorkbenchDocksState,
  WorkbenchExperienceMode,
  WorkbenchTheme,
} from '@/types/workbench';

export type {
  AccessibilitySettings,
  FontScaleMode,
  PipelineProgressState,
  WorkbenchDocksState,
  WorkbenchExperienceMode,
  WorkbenchTheme,
};

export interface WorkbenchModeContextValue {
  readonly mode: WorkbenchExperienceMode;
  readonly isExpress: boolean;
  readonly isAdvanced: boolean;
  readonly setMode: (mode: WorkbenchExperienceMode) => void;
  readonly toggleMode: () => void;
  readonly hudOpen: boolean;
  readonly setHudOpen: (open: boolean) => void;
  readonly toggleHud: () => void;
  readonly accessibility: AccessibilitySettings;
  readonly setTheme: (theme: WorkbenchTheme) => void;
  readonly setColorblindSafe: (enabled: boolean) => void;
  readonly setReducedMotion: (enabled: boolean) => void;
  readonly setFontScale: (scale: FontScaleMode) => void;
  readonly resetWorkbenchPreferences: () => void;
  readonly resetPipeline: () => void;
  readonly pipeline: PipelineProgressState;
  readonly markPipelineFlag: (key: keyof PipelineProgressState, value?: boolean) => void;
  readonly runtimeSettings: RuntimeSettings;
  readonly setRuntimeSettings: (next: RuntimeSettings) => void;
  readonly isLoading: boolean;
  readonly complianceAccepted: boolean;
  readonly complianceModalOpen: boolean;
  readonly acceptCompliance: () => void;
  readonly setComplianceModalOpen: (open: boolean) => void;
  readonly picoSafetySheetAcknowledged: boolean;
  readonly acknowledgePicoSafetySheet: () => void;
  readonly docks: WorkbenchDocksState;
  readonly toggleLeftDock: () => void;
  readonly toggleRightDock: () => void;
  readonly toggleBottomDock: () => void;
  readonly toggleBottomExpanded: () => void;
  readonly setDocksState: (next: Partial<WorkbenchDocksState>) => void;
}
