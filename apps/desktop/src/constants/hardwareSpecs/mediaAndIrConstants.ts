/**
 * @file constants/hardwareSpecs/mediaAndIrConstants.ts
 * @brief Terminal buffers, Pico diagnostics timing, Panasonic Kaseikyo IR, and FAT16B SD recovery constants.
 */

/** Terminal & SC0 Bridge rolling line retention caps */
export const SC0_BRIDGE_LOG_CAP = 200;
export const SERIAL_CONSOLE_LOG_CAP = 240;

/** Maximum IR repeat count supported by Panasonic HAL presets */
export const IR_MAX_REPEAT_COUNT = 3;

/** Safe RP2040 / RP2350 GPIO pins available for IRTX modulated output */
export const SAFE_PICO_IR_GPIOS: readonly number[] = Object.freeze([
  6, 7, 8, 9, 16, 17, 18, 19, 20, 21, 22,
]);

/** Candidate Spansion/NOR flash aperture sizes (MiB) scanned during address aliasing */
export const FLASH_CANDIDATE_SIZES_MB: readonly number[] = Object.freeze([16, 8, 4, 2]);

/** Pull-down threshold distinguishing floating vs driven 3.3V LVTTL logic pin */
export const PICO_FLOATING_PIN_VOLTS_THRESHOLD = 1.5;

/** Brownout alert floor distinguishing 0V idle/unplugged vs undervoltage fault */
export const PICO_BROWNOUT_FLOOR_VOLTS = 0.2;

/** Diagnostic Studio & serial/SC0 rolling capacities and timeouts */
export const PICO_DIAGNOSTIC_HISTORY_CAP = 30;
export const PICO_DIAGNOSTIC_DEFAULT_TIMEOUT_MS = 4000;
export const PICO_OTG_COMMAND_TIMEOUT_MS = 4000;
export const PICO_OTG_SHORT_TIMEOUT_MS = 3000;
export const PICO_STATUS_POLL_TIMEOUT_MS = 2000;
export const PICO_BLE_COMMAND_TIMEOUT_MS = 3500;
export const PICO_BLE_STATUS_TIMEOUT_MS = 2500;
export const PICO_BLE_DUMP_REPLY_TIMEOUT_MS = 5000;
export const PICO_BOOTSEL_REBOOT_WAIT_MS = 1600;
export const PICO_BOOTSEL_RECONNECT_POLL_MS = 500;
export const PICO_BOOTSEL_RECONNECT_MAX_ATTEMPTS = 12;
export const PICO_BOOTSEL_AUTOCONNECT_DELAY_MS = 400;
export const IN_CIRCUIT_LOG_REPLAY_STEP_MS = 80;
export const SC0_BRIDGE_MAX_LINES = 150;
export const SERIAL_LOG_TIMESTAMP_START = 11;
export const SERIAL_LOG_TIMESTAMP_END = 23;

/** Panasonic Kaseikyo / DIGA IR Runner SSOT constants */
export const PANASONIC_DVD_DEVICE_CODE = 0xb0;
export const PANASONIC_DEFAULT_SUBDEVICE = 0x00;
export const PANASONIC_BEACON_OBC = 0xfe;
export const IR_CAMERA_BEACON_PULSE_COUNT = 30;
export const IR_CAMERA_BEACON_INTERVAL_MS = 250;
export const IR_LONG_HOLD_THRESHOLD_MS = 1000;
export const IR_CATALOG_DEFAULT_SEARCH_LIMIT = 60;

/** Unsigned 32-bit integer upper bound & FAT16B (0x06) SD recovery card creator constants */
export const MAX_U32_VALUE = 0xffff_ffff;
export const SD_DEFAULT_VOLUME_MB = 32;
export const SD_MBR_FAT16B_TYPE_CODE = 0x06;
export const SD_MBR_FAT16B_TYPE_HEX = '0x06';
export const SD_MBR_START_LBA = 63;
export const SD_CONFIRM_TOKEN_PREFIX = 'CONFIRM-';
