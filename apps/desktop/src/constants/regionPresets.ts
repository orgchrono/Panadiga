/**
 * @file constants/regionPresets.ts
 * @brief SSOT presets and MMIO descriptors for TV/Region calibration, MAIN 3410PQ TBC bypasses, and DAVIS IDE probing.
 */

import {
  SSOT_DAVIS_MMIO_SPECS,
  SSOT_MAIN_TBC_BYPASS_SITES,
} from '@/models/generated/ssot';

export type RegionPresetLabelKey =
  | 'pipelines.calibration.presets.brPalM.label'
  | 'pipelines.calibration.presets.usNtsc.label'
  | 'pipelines.calibration.presets.euPal.label'
  | 'pipelines.calibration.presets.custom.label';

export type RegionPresetDescKey =
  | 'pipelines.calibration.presets.brPalM.desc'
  | 'pipelines.calibration.presets.usNtsc.desc'
  | 'pipelines.calibration.presets.euPal.desc'
  | 'pipelines.calibration.presets.custom.desc';

export type MainBypassLabelKey =
  | 'pipelines.tbcSd.bypasses.fpcStatus.label'
  | 'pipelines.tbcSd.bypasses.oddBranch.label'
  | 'pipelines.tbcSd.bypasses.oddInit.label'
  | 'pipelines.tbcSd.bypasses.hddCmd.label'
  | 'pipelines.tbcSd.bypasses.fmuDevinfo.label';

export type MainBypassDescKey =
  | 'pipelines.tbcSd.bypasses.fpcStatus.desc'
  | 'pipelines.tbcSd.bypasses.oddBranch.desc'
  | 'pipelines.tbcSd.bypasses.oddInit.desc'
  | 'pipelines.tbcSd.bypasses.hddCmd.desc'
  | 'pipelines.tbcSd.bypasses.fmuDevinfo.desc';

export type TvStandardSlug = 'ntsc' | 'pal_m' | 'pal' | 'secam';
export type LbsRegionPresetSlug = 'br_pal_m_r4' | 'us_ntsc_r1' | 'eu_pal_r2' | 'custom_inspected';
export type MainBypassId =
  | 'fpc_status_ctrl'
  | 'odd_state_branch'
  | 'odd_init_status'
  | 'hdd_cmd'
  | 'fmu_devinfo';

export const REGION_CALIBRATION_CONFIRM_TOKEN = 'CALIBRATE_REGION_COW';
export const TBC_BYPASS_CONFIRM_TOKEN = 'APPLY_MAIN_TBC_COW';
export const UPPER_NOR_CONFIRM_TOKEN = 'CONFIRM_UPPER_NOR';
export const HDD_CONFIRM_TOKEN_PREFIX = 'CONFIRM-';
export const SD_FAT16_MAX_BYTES = 2 * 1024 * 1024 * 1024;
export const IFODEV2_BYTE_SIZE = 2048;
export const DEV_BIN_BYTE_SIZE = 512;
export const VER061_DIGADIAG_RAW_BYTES = 262_144;
export const SD48_TOC_STRIDE_BYTES = 48;
export const SD48_MODEL_PREFIX_M_HEX = '0x4D';
export const LOADER_VER061_TIMER_MCU_RANGE = '0x440340b9..4101';
export const FACTORY_PROG061_DATE_TAG = '[05/11/01]';
export const DEFAULT_BGO_BOOTTRACE_MS = 15_000;

export const AIOF_MMIO_BASE = 0x8800_0000;
export const AIOF_VMODESEL_NTSC = 0x8020;
export const AIOF_VMODESEL_PAL_M = 0x8021;
export const AIOF_VMODESEL_PAL = 0x8027;
export const AIOF_FS0_STANDARD = 0x40f0;
export const AIOF_YC3_MVAGC_TBC = 0x0020;
export const AVDD_NPALCTL0_ADDR = 0x8980_0624;

export interface RegionCalibrationPresetSpec {
  readonly id: LbsRegionPresetSlug;
  readonly labelKey: RegionPresetLabelKey;
  readonly descKey: RegionPresetDescKey;
  readonly tvStandard: TvStandardSlug;
  readonly dvdRegionCode: number | null;
  readonly chassisFamily: string;
  readonly defaultModelCode: string;
  readonly defaultOemChar: string;
  readonly byteMutationSupport: 'METADATA_AND_DEV_OEM_ONLY';
}

export const REGION_CALIBRATION_PRESETS: readonly RegionCalibrationPresetSpec[] = Object.freeze([
  {
    id: 'br_pal_m_r4',
    labelKey: 'pipelines.calibration.presets.brPalM.label',
    descKey: 'pipelines.calibration.presets.brPalM.desc',
    tvStandard: 'pal_m',
    dvdRegionCode: 4,
    chassisFamily: 'M6930LB',
    defaultModelCode: 'EH55LB',
    defaultOemChar: 'M',
    byteMutationSupport: 'METADATA_AND_DEV_OEM_ONLY',
  },
  {
    id: 'us_ntsc_r1',
    labelKey: 'pipelines.calibration.presets.usNtsc.label',
    descKey: 'pipelines.calibration.presets.usNtsc.desc',
    tvStandard: 'ntsc',
    dvdRegionCode: 1,
    chassisFamily: 'M6930',
    defaultModelCode: 'EH55P',
    defaultOemChar: 'P',
    byteMutationSupport: 'METADATA_AND_DEV_OEM_ONLY',
  },
  {
    id: 'eu_pal_r2',
    labelKey: 'pipelines.calibration.presets.euPal.label',
    descKey: 'pipelines.calibration.presets.euPal.desc',
    tvStandard: 'pal',
    dvdRegionCode: 2,
    chassisFamily: 'M6930',
    defaultModelCode: 'EH55EG',
    defaultOemChar: 'E',
    byteMutationSupport: 'METADATA_AND_DEV_OEM_ONLY',
  },
  {
    id: 'custom_inspected',
    labelKey: 'pipelines.calibration.presets.custom.label',
    descKey: 'pipelines.calibration.presets.custom.desc',
    tvStandard: 'ntsc',
    dvdRegionCode: null,
    chassisFamily: 'M6930',
    defaultModelCode: 'EH55',
    defaultOemChar: 'P',
    byteMutationSupport: 'METADATA_AND_DEV_OEM_ONLY',
  },
]);

export interface MainBypassDescriptor {
  readonly id: MainBypassId;
  readonly vaHex: string;
  readonly offsetHex: string;
  readonly origHex: string;
  readonly patchedHex: string;
  readonly labelKey: MainBypassLabelKey;
  readonly descKey: MainBypassDescKey;
  readonly standaloneDefault: boolean;
}

const MAIN_BYPASS_I18N: Readonly<
  Record<MainBypassId, { readonly labelKey: MainBypassLabelKey; readonly descKey: MainBypassDescKey }>
> = {
  fpc_status_ctrl: {
    labelKey: 'pipelines.tbcSd.bypasses.fpcStatus.label',
    descKey: 'pipelines.tbcSd.bypasses.fpcStatus.desc',
  },
  odd_state_branch: {
    labelKey: 'pipelines.tbcSd.bypasses.oddBranch.label',
    descKey: 'pipelines.tbcSd.bypasses.oddBranch.desc',
  },
  odd_init_status: {
    labelKey: 'pipelines.tbcSd.bypasses.oddInit.label',
    descKey: 'pipelines.tbcSd.bypasses.oddInit.desc',
  },
  hdd_cmd: {
    labelKey: 'pipelines.tbcSd.bypasses.hddCmd.label',
    descKey: 'pipelines.tbcSd.bypasses.hddCmd.desc',
  },
  fmu_devinfo: {
    labelKey: 'pipelines.tbcSd.bypasses.fmuDevinfo.label',
    descKey: 'pipelines.tbcSd.bypasses.fmuDevinfo.desc',
  },
};

export const MAIN_TBC_BYPASS_SPECS: readonly MainBypassDescriptor[] = Object.freeze(
  SSOT_MAIN_TBC_BYPASS_SITES.map((site) => ({
    ...site,
    ...MAIN_BYPASS_I18N[site.id],
  })),
);

export const DAVIS_MMIO_SPECS = Object.freeze(SSOT_DAVIS_MMIO_SPECS);
