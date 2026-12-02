import { createHash } from 'node:crypto';
import { describe, expect, it } from 'vitest';
import {
  computeCanonicalNonceDigest,
  isValidNonceSha256Hex,
  sha256Hex,
} from './nonceDigest';

describe('nonceDigest pure SHA-256 & panadiga-nonce-v1 parity', () => {
  it('matches NIST FIPS 180-4 SHA-256 test vectors cleanly', () => {
    expect(sha256Hex('')).toBe('e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855');
    expect(sha256Hex('abc')).toBe('ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad');
    const multiBlock = 'abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq';
    expect(sha256Hex(multiBlock)).toBe(
      '248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1',
    );
  });

  it('matches Rust canonical_nonce_digest domain framing and UTF-8 bytes', () => {
    const samplePayload = 'ERASE 0x807F0000';
    const expected = createHash('sha256')
      .update(`panadiga-nonce-v1:pico_diag:${samplePayload}`, 'utf8')
      .digest('hex');
    const actual = computeCanonicalNonceDigest('pico_diag', samplePayload);
    expect(actual).toBe(expected);
    expect(computeCanonicalNonceDigest('  pico_diag  ', `  ${samplePayload} \t`)).toBe(expected);

    const utf8MultiBlock = `ação-p7501-${'🔥'.repeat(8)}-${'X'.repeat(80)}`;
    const expectedUtf8 = createHash('sha256')
      .update(`panadiga-nonce-v1:digaos_ssot:${utf8MultiBlock}`, 'utf8')
      .digest('hex');
    expect(computeCanonicalNonceDigest(' digaos_ssot ', ` ${utf8MultiBlock} `)).toBe(expectedUtf8);
    expect(
      computeCanonicalNonceDigest(' \t\uFEFFpico_diag\r\n', ' \u0085ERASE\f '),
    ).toBe('fc34b6a9a19ffcd51343f1c71605f321bc53bf89a58a1dc0716361e0707b2a19');
    expect(isValidNonceSha256Hex(actual)).toBe(true);
    expect(isValidNonceSha256Hex('short')).toBe(false);
    expect(isValidNonceSha256Hex('z'.repeat(64))).toBe(false);
  });
});
