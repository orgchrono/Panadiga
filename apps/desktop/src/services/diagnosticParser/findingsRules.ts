/**
 * @file services/diagnosticParser/findingsRules.ts
 * @brief Telemetry pattern matchers synchronized with `SSOT_DIAG_SIGNATURE_RULES` from Rust SSOT.
 */

import type { TranslationKey } from '@/i18n/translations';
import { translate } from '@/i18n/useTranslation';
import { SSOT_DIAG_SIGNATURE_RULES } from '@/models/generated/ssot';
import type { PicoDiagnosticResult } from '@/models/pico';

interface TelemetryFindingRule {
  readonly code: string;
  readonly severity: 'info' | 'warning' | 'error';
  readonly eventSymbol?: string;
  readonly pattern?: RegExp;
  readonly summaryKey: TranslationKey;
  readonly detailKey: TranslationKey;
}

const TELEMETRY_FINDING_RULES: ReadonlyArray<TelemetryFindingRule> = [
  {
    code: 'WDT_ACTIVE',
    severity: 'info',
    pattern: /\[WDT\]\s+wdt=ACTIVE/i,
    summaryKey: 'pico.findings.WDT_ACTIVE.summary',
    detailKey: 'pico.findings.WDT_ACTIVE.detail',
  },
  {
    code: 'SD_HW_OK',
    severity: 'info',
    eventSymbol: 'PICOFW_SSOT_DIAG_EVT_SD_HW_OK',
    summaryKey: 'pico.findings.SD_HW_OK.summary',
    detailKey: 'pico.findings.SD_HW_OK.detail',
  },
  {
    code: 'FAT_FAIL',
    severity: 'error',
    eventSymbol: 'PICOFW_SSOT_DIAG_EVT_FAT_FAIL',
    summaryKey: 'pico.findings.FAT_FAIL.summary',
    detailKey: 'pico.findings.FAT_FAIL.detail',
  },
  {
    code: 'SD_DIAG_LOAD_FAIL',
    severity: 'error',
    eventSymbol: 'PICOFW_SSOT_DIAG_EVT_SD_DIAG_LOAD_FAIL',
    summaryKey: 'pico.findings.SD_DIAG_LOAD_FAIL.summary',
    detailKey: 'pico.findings.SD_DIAG_LOAD_FAIL.detail',
  },
  {
    code: 'SD_UNCOMPRESS_FAIL',
    severity: 'error',
    eventSymbol: 'PICOFW_SSOT_DIAG_EVT_SD_UNCOMPRESS_FAIL',
    pattern: /SDDIAG\s+UNCOMPRESS\s+FAIL|fat\s+uncompress\s+error/i,
    summaryKey: 'pico.findings.SD_UNCOMPRESS_FAIL.summary',
    detailKey: 'pico.findings.SD_UNCOMPRESS_FAIL.detail',
  },
  {
    code: 'DIAG_EXEC',
    severity: 'info',
    eventSymbol: 'PICOFW_SSOT_DIAG_EVT_DIAG_EXEC',
    pattern: /Start\s+SDDIAG/i,
    summaryKey: 'pico.findings.DIAG_EXEC.summary',
    detailKey: 'pico.findings.DIAG_EXEC.detail',
  },
  {
    code: 'PANAMON_ACTIVE',
    severity: 'info',
    eventSymbol: 'PICOFW_SSOT_DIAG_EVT_PANAMON',
    summaryKey: 'pico.findings.PANAMON_ACTIVE.summary',
    detailKey: 'pico.findings.PANAMON_ACTIVE.detail',
  },
  {
    code: 'ODD_NO_TRAY_80045300',
    severity: 'warning',
    eventSymbol: 'PICOFW_SSOT_DIAG_EVT_ODD_TRAY_FAIL',
    summaryKey: 'pico.findings.ODD_NO_TRAY_80045300.summary',
    detailKey: 'pico.findings.ODD_NO_TRAY_80045300.detail',
  },
  {
    code: 'BGO_INIT_HALT',
    severity: 'warning',
    eventSymbol: 'PICOFW_SSOT_DIAG_EVT_BGO_FAIL',
    summaryKey: 'pico.findings.BGO_INIT_HALT.summary',
    detailKey: 'pico.findings.BGO_INIT_HALT.detail',
  },
  {
    code: 'HUNG_U99',
    severity: 'warning',
    eventSymbol: 'PICOFW_SSOT_DIAG_EVT_HUNG_U99',
    summaryKey: 'pico.findings.HUNG_U99.summary',
    detailKey: 'pico.findings.HUNG_U99.detail',
  },
  {
    code: 'LASER_APC_05MW_83A7',
    severity: 'error',
    eventSymbol: 'PICOFW_SSOT_DIAG_EVT_CD_APC_ERR',
    pattern: /\b83[\s:-]?A7\b/i,
    summaryKey: 'pico.findings.LASER_APC_05MW_83A7.summary',
    detailKey: 'pico.findings.LASER_APC_05MW_83A7.detail',
  },
  {
    code: 'SD_STATUS_MINUS_91006',
    severity: 'warning',
    eventSymbol: 'PICOFW_SSOT_DIAG_EVT_SD_ERR',
    pattern: /\b-0x1637e\b/i,
    summaryKey: 'pico.findings.SD_STATUS_MINUS_91006.summary',
    detailKey: 'pico.findings.SD_STATUS_MINUS_91006.detail',
  },
];

const UNIQUE_EVENT_SYMBOLS: readonly string[] = SSOT_DIAG_SIGNATURE_RULES.reduce<readonly string[]>(
  (acc, rule) => (acc.includes(rule.eventSymbol) ? acc : [...acc, rule.eventSymbol]),
  [],
);

const SSOT_NEEDLES_BY_EVENT: Readonly<Record<string, readonly string[]>> = Object.freeze(
  Object.fromEntries(
    UNIQUE_EVENT_SYMBOLS.map(symbol => [
      symbol,
      Object.freeze(
        SSOT_DIAG_SIGNATURE_RULES.filter(rule => rule.eventSymbol === symbol).map(rule =>
          rule.needle.toLowerCase(),
        ),
      ),
    ]),
  ),
);

function matchesTelemetryRule(rawOutput: string, lowerOutput: string, rule: TelemetryFindingRule): boolean {
  if (rule.pattern?.test(rawOutput)) {
    return true;
  }
  if (
    !rule.eventSymbol ||
    !Object.prototype.hasOwnProperty.call(SSOT_NEEDLES_BY_EVENT, rule.eventSymbol)
  ) {
    return false;
  }
  const needles = SSOT_NEEDLES_BY_EVENT[rule.eventSymbol];
  return needles ? needles.some(needle => lowerOutput.includes(needle)) : false;
}

export function extractTelemetryFindings(
  rawOutput: string
): NonNullable<PicoDiagnosticResult['findings']> {
  const lowerOutput = rawOutput.toLowerCase();
  return TELEMETRY_FINDING_RULES.filter(rule => matchesTelemetryRule(rawOutput, lowerOutput, rule)).map(
    ({ code, severity, summaryKey, detailKey }) => ({
      code,
      severity,
      summary: translate(summaryKey),
      detail: translate(detailKey),
    }),
  );
}
