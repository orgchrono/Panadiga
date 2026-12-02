/**
 * @file models/unbrick/sdInspectionAndKit.ts
 * @brief SD kit assembly, dual-family verification, FAT16/BPB inspection, and unbrick workspace DTOs.
 */

import type {
  MainPassthroughReport,
  MainPassthroughRspPlan,
  Prog061BgoInspection,
} from './passthroughAndBgo';

export interface SdUnbrickCheck {
  id: string;
  severity: 'pass' | 'warn' | 'fail' | string;
  title: string;
  detail: string;
}

export interface MbrPartitionRecord {
  slot: number;
  boot_flag: number;
  partition_type: number;
  type_name: string;
  lba_start: number;
  sector_count: number;
}

export interface FatBpbReport {
  oem_name: string;
  bytes_per_sector: number;
  sectors_per_cluster: number;
  cluster_size_bytes: number;
  reserved_sectors: number;
  num_fats: number;
  root_entry_count: number;
  total_sectors: number;
  media_descriptor: number;
  sectors_per_fat: number;
  hidden_sectors: number;
  fat_type_label: string;
  volume_label: string;
  data_clusters: number;
  computed_fat_kind: string;
}

export interface RootDirFileReport {
  name_8_3: string;
  attr: number;
  hidden: boolean;
  system: boolean;
  read_only: boolean;
  first_cluster: number;
  file_size: number;
  has_preceding_lfn: boolean;
  chain_clusters: number[];
  chain_contiguous: boolean;
  chain_complete: boolean;
}

export interface SdDiskInspectionReport {
  target: string;
  partition_scheme: string;
  mbr_partitions: MbrPartitionRecord[];
  active_partition_lba?: number | null;
  bpb?: FatBpbReport | null;
  digadiag_entry?: RootDirFileReport | null;
  pana_sd_entry?: RootDirFileReport | null;
  root_files_sample: string[];
  digadiag_payload_verified: boolean;
  overall_status: string;
  checks: SdUnbrickCheck[];
}

export interface DualFamilySlotResolution {
  hardware_family: string;
  tag_prefix: string;
  slot_index: number;
  model_prefix_byte_hex: string;
  model_prefix_is_m: boolean;
  list_sum_valid: boolean;
  fvu_sum_valid: boolean;
  module_offset: number;
  module_size: number;
  fvu_checksum_u32: number;
}

export interface DualFamilyParityReport {
  is_sd48_layout: boolean;
  m6930lb_prog061: DualFamilySlotResolution | null;
  m6930lb_main: DualFamilySlotResolution | null;
  m6930_prog061: DualFamilySlotResolution | null;
  m6930_main: DualFamilySlotResolution | null;
  m6930lb_drv: DualFamilySlotResolution | null;
  m6930_drv: DualFamilySlotResolution | null;
  dual_parity_ok: boolean;
  issues: string[];
}

export interface SdMediaVerificationReport {
  sd_root_dir: string;
  overall_status: string;
  digadiag_present: boolean;
  digadiag_exact_size_ok: boolean;
  digadiag_dst_addr_hex: string | null;
  digadiag_bgo_mode: string | null;
  pana_sd_present: boolean;
  pana_sd_toc_entries: number;
  pana_sd_list_sums_ok: boolean;
  pana_sd_prog061_mode: string | null;
  pana_sd_main_build: string | null;
  pana_sd_main_passthrough_mode: string | null;
  pana_sd_main_hdd_dynamic: boolean | null;
  digadiag_bgo_geometry?: string | null;
  pana_sd_prog061_bgo_geometry?: string | null;
  pana_sd_main_hdd_capacity_label?: string | null;
  pana_sd_prog061_sata_bridge_fix?: string | null;
  pana_sd_prog061_hdd_autoboot?: string | null;
  pana_sd_main_sata_bridge_fix?: string | null;
  pana_sd_main_bgo_geometry?: string | null;
  factory_unpatched_prog061_detected?: boolean;
  dual_family_parity?: DualFamilyParityReport | null;
  checks: SdUnbrickCheck[];
}

export type SdLoaderProfile = 'ver061' | 'ver063';

export interface SdUnbrickKitRequestDto {
  output_dir: string;
  pana_dvd_path?: string;
  prog061_path?: string;
  main_path?: string;
  drv_path?: string;
  bgo_mode?: 'auto_format' | 'bypass' | 'uart_monitor' | 'factory';
  allow_unsafe_auto_format?: boolean;
  main_passthrough_mode?: 'av_passthrough' | 'factory_original';
  loader_profile?: SdLoaderProfile;
  include_pana_sd?: boolean;
  unlock_hdd_dynamic?: boolean;
  hdd_target_gb?: number | null;
  write_extracted_sources?: boolean;
  expected_main_build?: string;
  allow_target_mismatch?: boolean;
  sata_bridge_reset_fix?: boolean;
  sata_hdd_autoboot?: boolean;
  main_bgo_retarget?: boolean;
  nor_autoboot_capsule?: boolean;
  m6930lb_localization?: boolean;
  localization_tv_profile?: string;
}

export interface SdUnbrickKitReport {
  output_dir: string;
  prog061_source: string;
  main_source: string | null;
  drv_source: string | null;
  bgo_mode_applied: string;
  loader_profile_applied?: string;
  main_passthrough_applied: string | null;
  hdd_capacity_applied: string | null;
  sata_bridge_reset_fix_applied?: boolean;
  m6930lb_localization_applied?: boolean;
  localization_tv_profile_applied?: string | null;
  sata_hdd_autoboot_applied?: boolean;
  main_bgo_retarget_applied?: boolean;
  nor_autoboot_capsule_applied?: boolean;
  digadiag_path: string;
  digadiag_sha256: string;
  pana_sd_path: string | null;
  pana_sd_sha256: string | null;
  sha256sums_path: string;
  verification: SdMediaVerificationReport;
}

export interface ExtractedFrmModuleReport {
  name: string;
  offset_hex: string;
  encrypted_size: number;
  decrypted_path: string;
  decrypted_sha256: string;
  unpacked_path: string | null;
  unpacked_size: number | null;
  dst_addr_hex: string | null;
  checksum_valid: boolean | null;
}

export interface FrmModuleExtractionReport {
  source_frm_path: string;
  container_format: string;
  output_dir: string;
  modules: ExtractedFrmModuleReport[];
}

export interface UnbrickHardwareFact {
  topic: string;
  verdict: string;
  evidence: string;
}

export interface WorkbenchRegionSummary {
  dev_bin_path: string | null;
  dev_bin_model: string | null;
  dev_bin_oem: string | null;
  main_build_profile: string | null;
  main_devinfo_state: string | null;
  recommended_tv_standard: string;
}

export interface WorkbenchBgoSummary {
  nor_dump_path: string;
  healthy: boolean;
  total_sectors: number;
  p1_active_count: number;
  p2_present_count: number;
  p2_missing_count: number;
  spare_count: number;
  corrupt_count: number;
  nfrom_file_count: number;
  ifodev2_model: string | null;
}

export interface UnbrickWorkspaceReport {
  workspace_root: string;
  discovered_pana_dvd: string | null;
  discovered_prog061: string | null;
  discovered_main_3410pq: string | null;
  discovered_drv: string | null;
  discovered_sd_dir: string | null;
  prog061_bgo: Prog061BgoInspection | null;
  main_passthrough: MainPassthroughReport | null;
  main_capacity: {
    patch_site_va_hex: string;
    is_dynamic_unclamped: boolean;
    effective_default_limit_gb: number;
  } | null;
  rsp_plan: MainPassthroughRspPlan;
  sd_verification: SdMediaVerificationReport | null;
  recommended_recovery_profile?: string;
  region_compat_summary?: WorkbenchRegionSummary | null;
  bgo_audit_summary?: WorkbenchBgoSummary | null;
  hardware_facts: UnbrickHardwareFact[];
  digadiag_vs_pana_notes: string[];
}
