/**
 * @file viewmodels/express/selfTestLogic.ts
 * @brief Non-destructive 1-Click Self-Test runner for Express Mode with passive P7501 Standby Guard.
 */

import {
  PICO_LVTTL_ABSOLUTE_MAX_VOLTS,
  PICO_MIN_VDD_THRESHOLD_VOLTS,
} from '@/constants';
import { translate } from '@/i18n/useTranslation';
import type {
  ExpressSelfTestReport,
  HardwareSsotSpec,
  SelfTestCheckId,
  SelfTestCheckResult,
  SelfTestCheckStatus,
} from '@/models';
import { getPicoStatus, listPicoSerialPorts } from '@/services/picoService';
import { inspectSafeTargetDisks } from '@/services/pipelineService';
import { fetchHardwareSsotSpec } from '@/services/systemService';
import { inspectSdCardTargets } from '@/services/unbrickService';
import {
  inspectOpticalBurners,
  runPreWriteEmuGate,
  validateHardwareProfiles,
} from '@/services/vaultService';
import { formatExpressError } from './sdMissionLogic';

const VOLTAGE_DECIMALS = 2;

export type {
  ExpressSelfTestReport,
  SelfTestCheckId,
  SelfTestCheckResult,
  SelfTestCheckStatus,
};

async function runProfilesSelfCheck(): Promise<{
  readonly check: SelfTestCheckResult;
  readonly spec: HardwareSsotSpec | null;
}> {
  try {
    const [report, spec] = await Promise.all([
      validateHardwareProfiles(),
      fetchHardwareSsotSpec(),
    ]);
    const passed =
      report.valid &&
      report.safetyChecksPassed > 0 &&
      spec.thresholds.max_vdd_ceiling_volts <= PICO_LVTTL_ABSOLUTE_MAX_VOLTS;
    return {
      spec,
      check: {
        id: 'profiles',
        status: passed ? 'pass' : 'fail',
        detail: passed
          ? translate('express.selfTest.profilesOk', {
              models: report.modelCount,
              checks: report.checksRun,
            })
          : translate('express.selfTest.profilesFail', {
              failed: report.checksFailed,
            }),
        technicalMetric: `SSOT VDD=${spec.thresholds.nominal_vdd_volts}V max=${spec.thresholds.max_vdd_ceiling_volts}V`,
      },
    };
  } catch (err) {
    return {
      spec: null,
      check: {
        id: 'profiles',
        status: 'fail',
        detail: formatExpressError(err),
      },
    };
  }
}

async function runEmulatorSelfCheck(): Promise<SelfTestCheckResult> {
  try {
    const gate = await runPreWriteEmuGate({
      targetKind: 'cleanroom_digadiag',
      loaderProfile: 'ver061',
    });
    const passed = gate.passed && gate.iplUntouched && gate.lethalMmioBlocked;
    return {
      id: 'emulator',
      status: passed ? 'pass' : 'fail',
      detail: passed
        ? translate('express.selfTest.emulatorOk', { steps: gate.executedSteps })
        : translate('express.selfTest.emulatorFail'),
      technicalMetric: `IPL=${String(gate.iplUntouched)} MMIO=${String(gate.lethalMmioBlocked)}`,
    };
  } catch (err) {
    return {
      id: 'emulator',
      status: 'fail',
      detail: formatExpressError(err),
    };
  }
}

async function runMediaSelfCheck(): Promise<SelfTestCheckResult> {
  try {
    const [sdTargets, opticalBurners, safeDisks] = await Promise.all([
      inspectSdCardTargets(),
      inspectOpticalBurners(),
      inspectSafeTargetDisks(),
    ]);
    const sdSafeCount = sdTargets.filter(d => d.safe_sd_target).length;
    const hddSafeCount = safeDisks.filter(d => d.safe_to_flash).length;
    return {
      id: 'media',
      status: 'pass',
      detail: translate('express.selfTest.mediaSummary', {
        sd: sdSafeCount,
        dvd: opticalBurners.length,
        hdd: hddSafeCount,
      }),
      technicalMetric: `SD=${sdTargets.length} (${sdSafeCount} safe) • DVD=${opticalBurners.length} • HDD=${safeDisks.length} (${hddSafeCount} safe)`,
    };
  } catch (err) {
    return {
      id: 'media',
      status: 'warn',
      detail: formatExpressError(err),
    };
  }
}

/** Strictly passive check: queries ports and at most 1 STATUS packet, stopping immediately on Standby / P-OFF. */
async function runPassiveProbeSelfCheck(minVddThreshold: number): Promise<{
  readonly check: SelfTestCheckResult;
  readonly standbyDetected: boolean;
}> {
  try {
    const ports = await listPicoSerialPorts();
    const firstPort = ports[0];
    if (!firstPort) {
      return {
        standbyDetected: false,
        check: {
          id: 'probe',
          status: 'info',
          detail: translate('express.selfTest.probeNoCable'),
        },
      };
    }

    const st = await getPicoStatus(firstPort);
    if (!st.connected) {
      return {
        standbyDetected: false,
        check: {
          id: 'probe',
          status: 'info',
          detail: translate('express.selfTest.probeNoCable'),
          technicalMetric: firstPort,
        },
      };
    }

    const standbyDetected =
      !st.target_powered ||
      st.vdd_volts < minVddThreshold ||
      st.nsw5v_high === false ||
      st.fault_latch === true;
    if (standbyDetected) {
      return {
        standbyDetected: true,
        check: {
          id: 'probe',
          status: 'warn',
          detail: translate('express.selfTest.probeStandby', {
            port: st.port || firstPort,
            volts: st.vdd_volts.toFixed(VOLTAGE_DECIMALS),
          }),
          technicalMetric: `VDD=${st.vdd_volts.toFixed(VOLTAGE_DECIMALS)}V • STATE=${st.core_state}`,
        },
      };
    }

    return {
      standbyDetected: false,
      check: {
        id: 'probe',
        status: 'pass',
        detail: translate('express.selfTest.probeReady', {
          port: st.port || firstPort,
          volts: st.vdd_volts.toFixed(VOLTAGE_DECIMALS),
        }),
        technicalMetric: `${st.chip_id || 'Pico'} • VDD=${st.vdd_volts.toFixed(VOLTAGE_DECIMALS)}V`,
      },
    };
  } catch (err) {
    return {
      standbyDetected: false,
      check: {
        id: 'probe',
        status: 'info',
        detail: formatExpressError(err),
      },
    };
  }
}

function resolveOverallSelfTestStatus(
  checks: readonly SelfTestCheckResult[],
  standbyDetected: boolean,
): SelfTestCheckStatus {
  if (checks.some(c => c.status === 'fail')) return 'fail';
  if (standbyDetected || checks.some(c => c.status === 'warn')) return 'warn';
  return 'pass';
}

export async function runExpressSelfTest(): Promise<ExpressSelfTestReport> {
  const [{ check: profilesCheck, spec }, emulatorCheck, mediaCheck] = await Promise.all([
    runProfilesSelfCheck(),
    runEmulatorSelfCheck(),
    runMediaSelfCheck(),
  ]);
  const minVddThreshold = spec?.thresholds.min_vdd_threshold_volts ?? PICO_MIN_VDD_THRESHOLD_VOLTS;
  const { check: probeCheck, standbyDetected } = await runPassiveProbeSelfCheck(minVddThreshold);
  const checks = [profilesCheck, emulatorCheck, mediaCheck, probeCheck] as const;

  return {
    ranAtIso: new Date().toISOString(),
    overallStatus: resolveOverallSelfTestStatus(checks, standbyDetected),
    standbyDetected,
    checks,
  };
}
