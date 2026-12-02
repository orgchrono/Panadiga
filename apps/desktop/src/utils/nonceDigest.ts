/**
 * @file utils/nonceDigest.ts
 * @brief Pure synchronous FP SHA-256 & canonical Plano B operation nonce digest helper (`panadiga-nonce-v1`).
 */

const BITS_PER_BYTE = 8;
const BITS_PER_WORD = 32;
const SHA_BLOCK_BYTES = 64;
const WORDS_PER_BLOCK = 16;
const ROUNDS_COUNT = 64;
const LENGTH_TRAILER_BYTES = 8;
const PAD_TERMINATOR_BYTE = 0x80;
const HEX_RADIX = 16;
const WORD_HEX_LEN = 8;
const SHA256_HEX_LEN = 64;
const TWO_POW_32 = 0x1_0000_0000;

const SHIFT_B0 = 24;
const SHIFT_B1 = 16;
const SHIFT_B2 = 8;
const SHIFT_B3 = 0;
const OFFSET_B0 = 0;
const OFFSET_B1 = 1;
const OFFSET_B2 = 2;
const OFFSET_B3 = 3;
const BYTES_PER_WORD = 4;

const S0_R1 = 7;
const S0_R2 = 18;
const S0_SH = 3;
const S1_R1 = 17;
const S1_R2 = 19;
const S1_SH = 10;
const SIG0_R1 = 2;
const SIG0_R2 = 13;
const SIG0_R3 = 22;
const SIG1_R1 = 6;
const SIG1_R2 = 11;
const SIG1_R3 = 25;

const LAG_7 = 7;
const LAG_15 = 15;
const LAG_16 = 16;

const SHA256_IV_HEX =
  '6a09e667bb67ae853c6ef372a54ff53a510e527f9b05688c1f83d9ab5be0cd19';

const SHA256_K_HEX =
  '428a2f9871374491b5c0fbcf' + 'e9b5dba53956c25b59f111f1923f82a4ab1c5ed5' +
  'd807aa9812835b01243185be550c7dc372be5d7480deb1fe9bdc06a7c19bf174' +
  'e49b69c1efbe47860fc19dc6240ca1cc2de92c6f4a7484aa5cb0a9dc76f988da' +
  '983e5152a831c66db00327c8bf597fc7c6e00bf3d5a7914706ca635114292967' +
  '27b70a852e1b21384d2c6dfc53380d13650a7354766a0abb81c2c92e92722c85' +
  'a2bfe8a1a81a664bc24b8b70c76c51a3d192e819d6990624f40e3585106aa070' +
  '19a4c1161e376c082748774c34b0bcb5391c0cb34ed8aa4a5b9cca4f682e6ff3' +
  '748f82ee78a5636f84c878148cc7020890befffaa4506cebbef9a3f7c67178f2';

function parseHexWords(hex: string): readonly number[] {
  return Array.from({ length: hex.length / WORD_HEX_LEN }, (_, idx) =>
    Number.parseInt(hex.slice(idx * WORD_HEX_LEN, (idx + 1) * WORD_HEX_LEN), HEX_RADIX) >>> 0,
  );
}

const SHA256_IV: readonly number[] = Object.freeze(parseHexWords(SHA256_IV_HEX));
const SHA256_K: readonly number[] = Object.freeze(parseHexWords(SHA256_K_HEX));

const rotr = (x: number, n: number): number => ((x >>> n) | (x << (BITS_PER_WORD - n))) >>> 0;

const add32 = (...nums: readonly number[]): number =>
  nums.reduce((acc, value) => (acc + value) >>> 0, 0);

function padMessageWords(bytes: Uint8Array): readonly number[] {
  const bitLen = bytes.length * BITS_PER_BYTE;
  const blockCount = Math.ceil((bytes.length + 1 + LENGTH_TRAILER_BYTES) / SHA_BLOCK_BYTES);
  const wordCount = blockCount * WORDS_PER_BLOCK;
  const hiBits = Math.floor(bitLen / TWO_POW_32) >>> 0;
  const loBits = bitLen >>> 0;
  const byteAt = (idx: number): number =>
    idx < bytes.length ? (bytes[idx] ?? 0) : idx === bytes.length ? PAD_TERMINATOR_BYTE : 0;

  return Array.from({ length: wordCount }, (_, wIdx) => {
    if (wIdx === wordCount - 2) return hiBits;
    if (wIdx === wordCount - 1) return loBits;
    const base = wIdx * BYTES_PER_WORD;
    return (
      ((byteAt(base + OFFSET_B0) << SHIFT_B0) |
        (byteAt(base + OFFSET_B1) << SHIFT_B1) |
        (byteAt(base + OFFSET_B2) << SHIFT_B2) |
        (byteAt(base + OFFSET_B3) << SHIFT_B3)) >>>
      0
    );
  });
}

function expandSchedule(blockWords: readonly number[]): readonly number[] {
  return Array.from({ length: ROUNDS_COUNT - WORDS_PER_BLOCK }).reduce<readonly number[]>(
    (w, _, offset) => {
      const t = WORDS_PER_BLOCK + offset;
      const w15 = w[t - LAG_15] ?? 0;
      const w2 = w[t - 2] ?? 0;
      const s0 = (rotr(w15, S0_R1) ^ rotr(w15, S0_R2) ^ (w15 >>> S0_SH)) >>> 0;
      const s1 = (rotr(w2, S1_R1) ^ rotr(w2, S1_R2) ^ (w2 >>> S1_SH)) >>> 0;
      return [...w, add32(s1, w[t - LAG_7] ?? 0, s0, w[t - LAG_16] ?? 0)];
    },
    blockWords,
  );
}

function compressBlock(hash: readonly number[], blockWords: readonly number[]): readonly number[] {
  const schedule = expandSchedule(blockWords);
  const next = schedule.reduce<readonly number[]>(
    ([a, b, c, d, e, f, g, h], wVal, round) => {
      const sig1 = (rotr(e, SIG1_R1) ^ rotr(e, SIG1_R2) ^ rotr(e, SIG1_R3)) >>> 0;
      const ch = ((e & f) ^ (~e & g)) >>> 0;
      const temp1 = add32(h, sig1, ch, SHA256_K[round] ?? 0, wVal);
      const sig0 = (rotr(a, SIG0_R1) ^ rotr(a, SIG0_R2) ^ rotr(a, SIG0_R3)) >>> 0;
      const maj = ((a & b) ^ (a & c) ^ (b & c)) >>> 0;
      const temp2 = add32(sig0, maj);
      return [add32(temp1, temp2), a, b, c, add32(d, temp1), e, f, g];
    },
    hash,
  );
  return hash.map((word, idx) => add32(word, next[idx] ?? 0));
}

/** Pure synchronous SHA-256 digest returning lowercase 64-character hex. */
export function sha256Hex(input: string): string {
  const bytes = new TextEncoder().encode(input);
  const padded = padMessageWords(bytes);
  const blockCount = padded.length / WORDS_PER_BLOCK;
  const finalHash = Array.from({ length: blockCount }).reduce<readonly number[]>(
    (hash, _, blockIdx) => {
      const start = blockIdx * WORDS_PER_BLOCK;
      return compressBlock(hash, padded.slice(start, start + WORDS_PER_BLOCK));
    },
    SHA256_IV,
  );
  return finalHash.map(w => (w >>> 0).toString(HEX_RADIX).padStart(WORD_HEX_LEN, '0')).join('');
}

const trimAsciiWhitespace = (raw: string): string =>
  raw.replace(/^[\t\n\f\r ]+|[\t\n\f\r ]+$/g, '');

/** Strict 64-char hex validator matching Rust `panadiga_bench::is_valid_nonce_sha256_hex`. */
export function isValidNonceSha256Hex(raw: string): boolean {
  const clean = trimAsciiWhitespace(raw);
  return clean.length === SHA256_HEX_LEN && /^[0-9a-f]{64}$/.test(clean.toLowerCase());
}

/** Canonical `panadiga-nonce-v1:{domain}:{payload}` SHA-256 hex digest matching Rust backend. */
export function computeCanonicalNonceDigest(domain: string, payload: string): string {
  return sha256Hex(
    `panadiga-nonce-v1:${trimAsciiWhitespace(domain)}:${trimAsciiWhitespace(payload)}`,
  );
}
