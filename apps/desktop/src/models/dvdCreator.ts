/**
 * @file models/dvdCreator.ts
 * @brief Domain models for Optical ISO 9660 (1x DAO) DIGA recovery disc synthesis and burning.
 */

import type { PreWriteGateReport } from './preWriteGate';
import type { SdLoaderProfile } from './unbrick/sdInspectionAndKit';

export type DvdCreatorStage =
  | 'synthesize_iso'
  | 'emu_gate_verify'
  | 'inspect_iso9660'
  | 'lockout_verify'
  | 'burn_optical1x'
  | 'readback_verify';

export interface DvdBurnProgressEvent {
  readonly target: string;
  readonly stage: DvdCreatorStage;
  readonly percent: number;
  readonly detail: string;
}

export interface OpticalBurnerDriveInfo {
  readonly deviceId: string;
  readonly displayName: string;
  readonly osBackend: string;
  readonly supportedWriteSpeedsKbps: readonly number[];
  readonly minWriteSpeedKbps: number;
  readonly minWriteSpeedLabel: string;
  readonly safeOpticalTarget: boolean;
  readonly expectedConfirmToken: string;
}

export interface Iso9660PlacedFileReport {
  readonly name_8_3: string;
  readonly extent_lba: number;
  readonly size_bytes: number;
  readonly sector_count: number;
  readonly sha256: string;
}

export interface Iso9660InspectionReport {
  readonly valid_pvd: boolean;
  readonly valid_terminator: boolean;
  readonly volume_id: string;
  readonly logical_block_size: number;
  readonly volume_space_sectors: number;
  readonly files: readonly Iso9660PlacedFileReport[];
  readonly overall_status: string;
}

export interface CreateDvdRecoveryDiscRequest {
  readonly burnerId?: string;
  readonly confirmToken?: string;
  readonly outputIsoPath?: string;
  readonly model?: string;
  readonly volumeLabel?: string;
  readonly loaderProfile?: SdLoaderProfile;
  readonly digadiagPath?: string;
  readonly panaDvdPath?: string;
  readonly cleanroomOnly?: boolean;
  readonly dryRun?: boolean;
  readonly sessionId?: string;
  readonly nonceId?: string;
}

export interface DvdCreatorReport {
  readonly target: string;
  readonly targetKind: string;
  readonly model: string;
  readonly volumeLabel: string;
  readonly cleanroomOnly: boolean;
  readonly bytesWritten: number;
  readonly isoSha256: string;
  readonly writeSpeedPolicy: string;
  readonly burnCommandPreview: string | null;
  readonly files: readonly Iso9660PlacedFileReport[];
  readonly emuGate: PreWriteGateReport;
  readonly inspection: Iso9660InspectionReport;
  readonly nextSteps: readonly string[];
}
