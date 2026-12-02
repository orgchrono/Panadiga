/**
 * @file models/unbrick/passthroughAndBgo.ts
 * @brief BGO, MAIN TBC passthrough, RSP callback plan, and NOR dumper stub models.
 */

export interface Prog061BgoSiteStatus {
  va_hex: string;
  file_offset_hex: string;
  state: string;
  bytes_hex: string;
}

export interface Prog061BgoInspection {
  raw_size: number;
  raw_sha256: string;
  detected_mode: string;
  bgo_target_geometry?: string;
  bgo_sum_site: Prog061BgoSiteStatus;
  devinfo_site: Prog061BgoSiteStatus;
  bgo_init_hook_site: Prog061BgoSiteStatus;
}

export interface MainPassthroughSiteReport {
  name: string;
  description: string;
  va_hex: string;
  file_offset_hex: string;
  length: number;
  state: string;
  current_bytes_hex: string;
  rsp_passthrough_frame: string;
  rsp_factory_frame: string;
}

export interface MainPassthroughReport {
  file_size: number;
  expected_size_match: boolean;
  detected_mode: string;
  sites: MainPassthroughSiteReport[];
  output_path: string | null;
  applied_mode: string | null;
}

export interface MainPassthroughRspPlan {
  handshake_hex: string;
  nak_byte_hex: string;
  serial_state_base_va: string;
  serial_callback_va: string;
  isr_ctx_ptr_va: string;
  isr_saved_pc_offset: string;
  passthrough_frames: string[];
  factory_restore_frames: string[];
  callback_write_frame: string | null;
  pico_cli_shortcuts: string[];
}

export interface NorDumperStubResult {
  start_addr: string;
  total_len_bytes: number;
  block_size: number;
  load_addr: string;
  raw_stub_bytes: number;
  wrapped_digadiag: boolean;
  output_bytes: number;
  written_path: string | null;
  stub_hex: string;
}

export type BgoMode = 'auto_format' | 'bypass' | 'uart_monitor' | 'factory';
export type MainPassthroughMode = 'av_passthrough' | 'factory_original';
export type HddCapacityTargetOption = 'dynamic' | '250' | '400' | '300' | '200' | '160' | '120' | '80';
