/**
 * @file services/diagnosticParser/dumpParsers.ts
 * @brief Pure parsers for Pico DUMP hex word rows and little-endian byte extraction.
 */

import type { DumpWordRow } from '@/models/pico';

const HEX_RADIX = 16;
const BYTE_MASK = 0xff;
const SHIFT_BYTE_1 = 8;
const SHIFT_BYTE_2 = 16;
const SHIFT_BYTE_3 = 24;
const FULL_DUMP_ADDR_REGEX = /^[0-9a-fA-F]{8}$/;
const COMPACT_DUMP_ADDR_REGEX = /^[0-9a-fA-F]{4,8}$/;
const HEX_WORD_REGEX = /^[0-9a-fA-F]{8}$/;
const ASCII_PRINTABLE_MIN = 0x20;
const ASCII_PRINTABLE_MAX = 0x7e;

interface ParsedDumpLine {
  readonly addrHex: string;
  readonly parsedAddr: number;
  readonly words: string[];
  readonly bytes: number[];
}

function parseDumpLine(rawLine: string, addrRegex: RegExp): ParsedDumpLine | null {
  const trimmed = rawLine.trim();
  const colonIdx = trimmed.indexOf(':');
  if (colonIdx <= 0) return null;

  const addrRaw = trimmed.slice(0, colonIdx).trim().replace(/^0x/i, '');
  if (!addrRegex.test(addrRaw)) return null;

  const parsedAddr = Number.parseInt(addrRaw, HEX_RADIX);
  if (Number.isNaN(parsedAddr)) return null;

  const valsPart = trimmed.slice(colonIdx + 1).trim();
  const decodedTokens = valsPart
    .split(/\s+/)
    .map(tok => tok.replace(/^0x/i, ''))
    .filter(cleanTok => HEX_WORD_REGEX.test(cleanTok))
    .map(cleanTok => {
      const value = Number.parseInt(cleanTok, HEX_RADIX) >>> 0;
      return {
        word: `0x${cleanTok.toUpperCase()}`,
        leBytes: [
          value & BYTE_MASK,
          (value >>> SHIFT_BYTE_1) & BYTE_MASK,
          (value >>> SHIFT_BYTE_2) & BYTE_MASK,
          (value >>> SHIFT_BYTE_3) & BYTE_MASK,
        ],
      };
    });

  return {
    addrHex: addrRaw.toUpperCase(),
    parsedAddr,
    words: decodedTokens.map(token => token.word),
    bytes: decodedTokens.flatMap(token => token.leBytes),
  };
}

export function parseDumpRows(rawOutput: string): DumpWordRow[] {
  return rawOutput
    .split(/\r?\n/)
    .flatMap(line => {
      const parsed = parseDumpLine(line, FULL_DUMP_ADDR_REGEX);
      if (!parsed || parsed.words.length === 0) return [];
      const ascii = parsed.bytes
        .map(b =>
          b >= ASCII_PRINTABLE_MIN && b <= ASCII_PRINTABLE_MAX ? String.fromCharCode(b) : '.',
        )
        .join('');
      return [
        {
          address: `0x${parsed.addrHex}`,
          words: parsed.words,
          ascii,
        },
      ];
    });
}

/**
 * Decodes `ADDR: w0 w1 w2 w3` lines returned by the Pico `DUMP` command into a Little-Endian byte array.
 */
export function parseP7501DumpBytes(rawOutput: string): { baseAddress: number | null; bytes: number[] } {
  const parsedLines = rawOutput
    .split(/\r?\n/)
    .map(rawLine => parseDumpLine(rawLine, COMPACT_DUMP_ADDR_REGEX))
    .filter((item): item is ParsedDumpLine => item !== null);

  return {
    baseAddress: parsedLines[0]?.parsedAddr ?? null,
    bytes: parsedLines.flatMap(item => item.bytes),
  };
}
