import { describe, expect, it } from 'vitest';
import { DIGAOS_CONFIG } from '@/models/generated/digaos';
import { handleMockCommand } from '@/test/mocks/mockDispatcher';
import { mintCanonicalOperationNonce } from './benchStreamService';
import {
  applySiliconVolatilePatch,
  normalizeSiliconAddrHex,
  normalizeSiliconPatchHex,
  rollbackSiliconPatches,
} from './siliconExplorerService';
import {
  fetchSsotStudioBundle,
  rgb565ToCssHex,
  saveSsotCustomConfig,
  validateSsotCustomConfig,
} from './ssotStudioService';

describe('DigaOS SSOT Studio & Silicon Explorer helpers', () => {
  it('converts RGB565 panel swatches into deterministic CSS hex values', () => {
    expect(rgb565ToCssHex('0x0000')).toBe('#000000');
    expect(rgb565ToCssHex('0xFFFF')).toBe('#ffffff');
    expect(rgb565ToCssHex('0xF800')).toBe('#ff0000');
    expect(rgb565ToCssHex('0x07E0')).toBe('#00ff00');
    expect(rgb565ToCssHex('0x001F')).toBe('#0000ff');
  });

  it('ships complete declarative DigaOS menus, themes, power profiles and multi-SoC targets', () => {
    expect(DIGAOS_CONFIG.prompt).toBe('DIGAOS>');
    expect(DIGAOS_CONFIG.menus.length).toBeGreaterThanOrEqual(4);
    expect(DIGAOS_CONFIG.themes.length).toBeGreaterThanOrEqual(3);
    expect(DIGAOS_CONFIG.power_profiles.length).toBeGreaterThanOrEqual(2);
    expect(DIGAOS_CONFIG.soc_targets.some((s) => s.soc_core_id === 'mn10300_am34' && s.mmio_verified)).toBe(true);
    expect(
      DIGAOS_CONFIG.soc_targets.filter((s) => !s.mmio_verified).every((s) => !s.is_primary_executable),
    ).toBe(true);
  });

  it('normalizes volatile addresses and payloads before nonce binding and recomputes FNV-1a SSOT hashes', async () => {
    const canonicalAddr = normalizeSiliconAddrHex('570df34a');
    const canonicalPatch = normalizeSiliconPatchHex(' 40f0 ');
    expect(canonicalAddr).toBe('0x570DF34A');
    expect(canonicalPatch).toBe('40F0');

    const preRbNonce = await mintCanonicalOperationNonce(
      'ram_probe',
      'ndb_rollback',
      'ndb_rollback',
      'COM10',
    );
    await expect(rollbackSiliconPatches('COM10', preRbNonce)).rejects.toThrow(/No live volatile/i);

    await expect(
      applySiliconVolatilePatch('COM10', '570df34a', ' 40f0 ', 'u16', true),
    ).rejects.toThrow(/nonce/i);

    const patchNonce = await mintCanonicalOperationNonce(
      'ram_probe',
      canonicalAddr,
      'ndb_volatile_patch',
      `COM10:u16:${canonicalPatch}`,
    );
    const diff = await applySiliconVolatilePatch(
      'COM10',
      '570df34a',
      ' 40f0 ',
      'u16',
      true,
      patchNonce,
    );
    expect(diff.changes.length).toBe(2);

    const rbNonce = await mintCanonicalOperationNonce(
      'ram_probe',
      'ndb_rollback',
      'ndb_rollback',
      'COM10',
    );
    const rb = await rollbackSiliconPatches('COM10', rbNonce);
    expect(rb.restored_ops).toBe(1);
    expect(rb.restored_bytes).toBe(2);
    expect(rb.verified_clean).toBe(true);

    const bundle = await fetchSsotStudioBundle();
    expect(bundle.rawJson.endsWith('\n')).toBe(true);

    const badGuard = {
      ...DIGAOS_CONFIG,
      power_profiles: DIGAOS_CONFIG.power_profiles.map((p, idx) =>
        idx === 0 ? { ...p, lethal_mmio_guard: false } : p,
      ),
    };
    const badVal = await validateSsotCustomConfig(JSON.stringify(badGuard));
    expect(badVal.valid).toBe(false);

    const modified = {
      ...DIGAOS_CONFIG,
      themes: DIGAOS_CONFIG.themes.map((t, i) => (i === 0 ? { ...t, contrast_level: 77 } : t)),
    };
    const raw = JSON.stringify(modified, null, 2);
    const val = await validateSsotCustomConfig(raw);
    expect(val.valid).toBe(true);
    expect(val.contractHashHex).not.toBe('0x8B2A9983');
    expect(val.payloadSha256).toMatch(/^[0-9a-f]{64}$/);

    const badNonce = await mintCanonicalOperationNonce(
      'profile_promote',
      'digaos_ssot',
      'digaos_ssot',
      val.payloadSha256.replace(/./g, '0'),
    );
    await expect(saveSsotCustomConfig(raw, badNonce)).rejects.toThrow(/digest|nonce/i);

    const ssotNonce = await mintCanonicalOperationNonce(
      'profile_promote',
      'digaos_ssot',
      'digaos_ssot',
      val.payloadSha256,
    );
    const saved = await saveSsotCustomConfig(raw, ssotNonce);
    expect(saved.saved).toBe(true);
    expect(saved.contractHashHex).toBe(val.contractHashHex);
    expect(saved.updatedPaths).toContain('firmware/digaos/generated/digaos_ssot.h');

    await expect(
      handleMockCommand('ssot_studio_save_custom_config', { configJson: raw }),
    ).rejects.toThrow(/nonce/i);
  });
});
