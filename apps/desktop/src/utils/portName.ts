/**
 * @file utils/portName.ts
 * @brief Canonical P7501 serial/transport port target normalization mirroring Rust `extract_port_name`.
 */

/** Strips display descriptions (`"COM10 (Raspberry Pi Pico)"` -> `"COM10"`) and defaults empty to `'auto'`. */
export function extractCanonicalPortTarget(rawPort?: string | null): string {
  const trimmed = (rawPort ?? '').trim();
  if (!trimmed) {
    return 'auto';
  }
  return trimmed.split(/\s+/)[0] || trimmed;
}
