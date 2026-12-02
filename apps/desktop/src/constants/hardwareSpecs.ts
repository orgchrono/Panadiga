/**
 * @file constants/hardwareSpecs.ts
 * @brief Immutable Physical Hardware Specifications & Functional SSOT Builder barrel.
 */

export * from './hardwareSpecs/catalogTokens';
export * from './hardwareSpecs/physicalConstants';
export * from './hardwareSpecs/probeDefaults';
export {
  buildCanonicalHardwareSsotSpec,
  CANONICAL_HARDWARE_SSOT_SPEC,
  type SupportedLocale,
} from './hardwareSpecs/ssotBuilder';
