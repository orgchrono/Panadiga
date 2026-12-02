/**
 * @file services/picoClientGuard.ts
 * @brief Shared DRY client-side Pico command guard & translated error formatter across BLE, USB-OTG, Serial Console, and Diagnostic Studio.
 */

import { translate } from '@/i18n/useTranslation';
import {
  PICO_GUARD_ERROR_KEYS,
  validateInteractivePicoCommandClient,
  type PicoCommandGuardReason,
} from '@/utils/picoCommandGuard';

export type ClientPicoCommandGuardOutcome =
  | { readonly ok: true; readonly command: string }
  | {
      readonly ok: false;
      readonly reason: PicoCommandGuardReason;
      readonly errorMessage: string;
    };

export function guardPicoClientCommand(rawCommand: string): ClientPicoCommandGuardOutcome {
  const res = validateInteractivePicoCommandClient(rawCommand);
  if (res.ok) {
    return res;
  }
  if (res.reason === 'empty') {
    return {
      ok: false,
      reason: 'empty',
      errorMessage: translate(PICO_GUARD_ERROR_KEYS.ascii),
    };
  }
  return {
    ok: false,
    reason: res.reason,
    errorMessage: translate(PICO_GUARD_ERROR_KEYS[res.reason], { head: res.head }),
  };
}
