/**
 * @file models/davisProbe.ts
 * @brief Domain models for DAVIS CH0/CH1 IDE diagnostic probing and ATA IDENTIFY reports.
 */

export type DavisChannelId = 'ch0' | 'ch1';
export type DavisDriveSelector = 'master' | 'slave';
export type DavisHangClassification =
  | 'floating_bus'
  | 'reset_stuck_or_unclocked'
  | 'bsy_iordy_hang'
  | 'cs_jumper_or_slave_contention'
  | 'atapi_signature_detected'
  | 'ata_ready'
  | 'unknown';

export interface DavisTaskfileSnapshot {
  readonly data: number;
  readonly err: number;
  readonly seccnt: number;
  readonly lbalo: number;
  readonly lbamid: number;
  readonly lbahi: number;
  readonly devsel: number;
  readonly status: number;
  readonly altstat: number;
  readonly sentinel: number;
}

export interface AtaIdentifyInfo {
  readonly word0: number;
  readonly is_atapi: boolean;
  readonly model: string;
  readonly serial_number: string;
  readonly firmware_revision: string;
  readonly lba28_sectors: number;
  readonly lba48_supported: boolean;
  readonly lba48_sectors: number;
  readonly effective_sectors: number;
  readonly capacity_bytes: number;
  readonly mirror_main_lba: number | null;
  readonly word63_mwdma: number;
  readonly mwdma2_supported: boolean;
  readonly mwdma_active_mode: number | null;
  readonly word88_udma: number;
  readonly udma_supported_mask: number;
  readonly udma_active_mode: number | null;
}

export interface DavisProbeReport {
  readonly c0001008_before: number;
  readonly c0001008_after: number;
  readonly fe_released: boolean;
  readonly ch0_taskfile: DavisTaskfileSnapshot;
  readonly ch1_raw: DavisTaskfileSnapshot;
  readonly ch1_master: DavisTaskfileSnapshot;
  readonly ch1_slave: DavisTaskfileSnapshot;
  readonly ch1_2b_reset: DavisTaskfileSnapshot | null;
  readonly ch1_2c_reset: DavisTaskfileSnapshot | null;
  readonly fun_cd4d_rc: number;
  readonly ch1_struct_hex: string;
  readonly identify_sentinel: number | null;
  readonly identify_post_altstat: number | null;
  readonly identify_info: AtaIdentifyInfo | null;
  readonly classification: DavisHangClassification;
  readonly step_logs: readonly string[];
}

export interface PicoProbeDavisIdeRequest {
  readonly portName: string;
  readonly drive?: DavisDriveSelector;
  readonly bootMode?: string;
  readonly bootTimeoutMs?: number;
  readonly nonceId?: string;
}

export interface PicoProbeDavisIdeResponse {
  readonly port: string;
  readonly driveSelHex: string;
  readonly lethal0xc000100cBlocked: boolean;
  readonly report: DavisProbeReport;
}
