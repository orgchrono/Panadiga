import { describe, expect, it } from 'vitest';
import { DIGAOS_CONFIG } from '@/models/generated/digaos';
import { handleMockCommand } from '@/test/mocks/mockDispatcher';
import {
  applySiliconVolatilePatch,
  normalizeSiliconAddrHex,
  normalizeSiliconPatchHex,
} from './siliconExplorerService';
import {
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
    expect(normalizeSiliconAddrHex('570df34a')).toBe('0x570DF34A');
    expect(normalizeSiliconPatchHex(' 40f0 ')).toBe('40F0');

    const diff = await applySiliconVolatilePatch('COM10', '570df34a', ' 40f0 ', 'u16', true);
    expect(diff.changes.length).toBe(2);

    const modified = {
      ...DIGAOS_CONFIG,
      themes: DIGAOS_CONFIG.themes.map((t, i) => (i === 0 ? { ...t, contrast_level: 77 } : t)),
    };
    const raw = JSON.stringify(modified, null, 2);
    const val = await validateSsotCustomConfig(raw);
    expect(val.valid).toBe(true);
    expect(val.contractHashHex).not.toBe('0x8B2A9983');

    const saved = await saveSsotCustomConfig(raw, val.contractHashHex);
    expect(saved.saved).toBe(true);
    expect(saved.contractHashHex).toBe(val.contractHashHex);

    await expect(
      handleMockCommand('ssot_studio_save_custom_config', { configJson: raw }),
    ).rejects.toThrow(/nonce/i);
  });
});
