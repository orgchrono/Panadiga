/**
 * @file services/diagnosticParser/pincheckAndBusParsers.ts
 * @brief Pure parsers for P7501 PINCHECK pin states, bus transitions, VDD voltage, and NOR sizes.
 */

import { FLASH_CANDIDATE_SIZES_MB } from '@/constants';
import type { BusTransitionRow, PincheckRow } from '@/models/pico';

const MIN_PINCHECK_COLUMNS = 5;
const PIN_COL_STATE_INDEX = 4;
const PIN_COL_PULL_UP_INDEX = 3;
const PIN_COL_PULL_DOWN_INDEX = 2;
const VDD_MIN_VALID = 0.01;

export function parsePincheckRows(rawOutput: string): { rows: PincheckRow[]; riseTime: string | null } {
  const lines = rawOutput.split(/\r?\n/).map(line => line.trim());

  const rows: PincheckRow[] = lines.flatMap(trimmed => {
    if (
      !trimmed.includes('|') ||
      (!trimmed.startsWith('GP') && !trimmed.includes('Pin')) ||
      trimmed.startsWith('Pin ') ||
      trimmed.includes('---+')
    ) {
      return [];
    }
    const parts = trimmed.split('|').map(s => s.trim());
    if (parts.length < MIN_PINCHECK_COLUMNS) {
      return [];
    }
    return [
      {
        pin_label: parts[0],
        hiz: parts[1],
        pull_down: parts[PIN_COL_PULL_DOWN_INDEX],
        pull_up: parts[PIN_COL_PULL_UP_INDEX],
        state: parts[PIN_COL_STATE_INDEX],
      },
    ];
  });

  const riseLine = lines.find(trimmed => trimmed.includes('XRESET Release Rise Time'));
  const colonIdx = riseLine ? riseLine.indexOf(':') : -1;
  const riseTime = riseLine && colonIdx >= 0 ? riseLine.slice(colonIdx + 1).trim() : null;

  return { rows, riseTime };
}

export function parseTransitionRows(rawOutput: string): BusTransitionRow[] {
  return rawOutput
    .split(/\r?\n/)
    .map(line => line.trim())
    .flatMap(trimmed => {
      if (!trimmed.includes('Final=') || !trimmed.includes('Transitions=') || !trimmed.includes(':')) {
        return [];
      }
      const colonIdx = trimmed.indexOf(':');
      const left = trimmed.slice(0, colonIdx).trim();
      const right = trimmed.slice(colonIdx + 1);
      const finalMatch = right.match(/Final=(\d+)/);
      const transMatch = right.match(/Transitions=(\d+)/);
      const leftParts = left.split(/\s+/);
      return [
        {
          signal: leftParts[0] || 'SIG',
          gpio: (leftParts[1] || '').replace(/[()]/g, ''),
          final_level: finalMatch ? Number.parseInt(finalMatch[1], 10) : null,
          transitions: transMatch ? Number.parseInt(transMatch[1], 10) : 0,
        },
      ];
    });
}

export function parseVddVolts(rawOutput: string): number | null {
  const match = rawOutput.match(/VDD[=:\s]+(\d+(?:\.\d+)?)\s*V/i);
  if (!match) return null;
  const v = Number.parseFloat(match[1]);
  return Number.isFinite(v) && v > VDD_MIN_VALID ? v : null;
}

export function parseCapturedBytes(rawOutput: string): number | null {
  const match = rawOutput.match(/(\d+)\s+bytes/i);
  return match ? Number.parseInt(match[1], 10) : null;
}

export function parseFlashMb(rawOutput: string): number | null {
  return FLASH_CANDIDATE_SIZES_MB.find(mb => rawOutput.includes(`${mb} MB`)) ?? null;
}
