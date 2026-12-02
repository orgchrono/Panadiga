import { describe, expect, it } from 'vitest';
import type { DynamicKeymapProfile, DynamicRemoteKey } from '@/models/ir';
import {
  isDynamicKeymapProfile,
  isDynamicKeymapProfileArray,
  isDynamicRemoteKey,
} from './typeGuards';

const VALID_KEY: DynamicRemoteKey = {
  id: 'pwr',
  label: 'Power',
  section: 'POWER_INPUT',
  protocol: 'KASEIKYO',
  device: 176,
  subdevice: 0,
  obc: 61,
  respect_remote_mode: false,
  pronto_hex: null,
  tone: 'DANGER',
  confirm_required: false,
  wire_preview: '02 20 B0 00 3D 8D',
};

const VALID_PROFILE: DynamicKeymapProfile = {
  id: 'diga_eh55',
  name: 'Panasonic DMR-EH55',
  source_codeset_id: 'curated_diga_eh55_eur7659',
  category: 'DIGA',
  keys: [VALID_KEY],
  is_user_modified: false,
};

describe('typeGuards strict IR keymap validation', () => {
  it('accepts valid DynamicRemoteKey and DynamicKeymapProfile records', () => {
    expect(isDynamicRemoteKey(VALID_KEY)).toBe(true);
    expect(isDynamicRemoteKey({ ...VALID_KEY, pronto_hex: '0000 0070' })).toBe(true);
    expect(isDynamicKeymapProfile(VALID_PROFILE)).toBe(true);
    expect(isDynamicKeymapProfileArray([VALID_PROFILE])).toBe(true);
  });

  it('rejects profiles or keys with missing metadata, invalid enums, or non-finite numbers', () => {
    expect(isDynamicRemoteKey({ ...VALID_KEY, obc: Number.NaN })).toBe(false);
    expect(isDynamicRemoteKey({ ...VALID_KEY, section: 'INVALID_SECTION' })).toBe(false);
    expect(isDynamicRemoteKey({ ...VALID_KEY, protocol: 'RC5' })).toBe(false);
    expect(isDynamicRemoteKey({ ...VALID_KEY, tone: 'UNKNOWN_TONE' })).toBe(false);

    const { source_codeset_id: _omitted, ...missingCodeset } = VALID_PROFILE;
    expect(isDynamicKeymapProfile(missingCodeset)).toBe(false);
    expect(isDynamicKeymapProfile({ ...VALID_PROFILE, category: 'BAD_CAT' })).toBe(false);
    expect(isDynamicKeymapProfile({ ...VALID_PROFILE, is_user_modified: 'yes' })).toBe(false);
    expect(
      isDynamicKeymapProfile({
        ...VALID_PROFILE,
        keys: [{ ...VALID_KEY, device: Number.POSITIVE_INFINITY }],
      }),
    ).toBe(false);
    expect(isDynamicKeymapProfileArray([VALID_PROFILE, missingCodeset])).toBe(false);
  });
});
