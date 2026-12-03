import { useCallback, useEffect, useState } from 'react';
import {
  PICO_DIAGNOSTIC_DEFAULT_TIMEOUT_MS,
  PICO_DIAGNOSTIC_HISTORY_CAP,
} from '@/constants';
import { translate } from '@/i18n/useTranslation';
import type {
  HardwareSsotSpec,
  PicoCommandCategory,
  PicoDiagnosticResult,
  SerialLogEntry,
} from '@/models';
import { requestAndroidNativeNonce, sendAndroidUsbOtgCommand } from '@/services/androidBridge';
import { bleService } from '@/services/bleService';
import { mintCanonicalOperationNonce } from '@/services/benchStreamService';
import { parseDiagnosticOutput } from '@/services/diagnosticParser';
import { guardPicoClientCommand } from '@/services/picoClientGuard';
import {
  executePicoDiagnostic,
  parsePicoDiagnosticOutput,
  subscribePicoDiagnosticResult,
} from '@/services/picoService';
import { useActiveAppStore } from '@/store/hooks';
import { ingestP7501DumpOutput } from '@/store/nvramCaptureBridge';
import {
  updatePicoSessionDiagnostic,
  updatePicoSessionRunningCommand,
} from '@/store/picoSessionBridge';
import { interactivePicoCommandRequiresNonce } from '@/utils/picoCommandGuard';
import { extractCanonicalPortTarget } from '@/utils/portName';
import { registerAsyncSubscriptions } from '@/utils/subscription';

async function dispatchDirectMobileDiagnostic(
  selectedPort: string,
  safeCommand: string,
  timeoutMs: number,
  executeDirect: (
    transportTag: string,
    runTransport: () => Promise<{ ok: boolean; output: string }>,
  ) => Promise<PicoDiagnosticResult>,
): Promise<PicoDiagnosticResult | null> {
  const requiresNonce = interactivePicoCommandRequiresNonce(safeCommand);
  if (selectedPort.startsWith('ANDROID-USB-OTG')) {
    const nativeNonce = requiresNonce
      ? requestAndroidNativeNonce('nor_write', selectedPort, 'android_otg', safeCommand)
      : undefined;
    return executeDirect('USB-OTG', async () =>
      sendAndroidUsbOtgCommand(safeCommand, timeoutMs, nativeNonce),
    );
  }
  if (selectedPort.startsWith('BLE_')) {
    if (!bleService.isConnected()) {
      return executeDirect('BLE NUS', async () => {
        throw new Error(translate('errors.ble.channelNotConnected'));
      });
    }
    const nativeNonce = requiresNonce
      ? requestAndroidNativeNonce('nor_write', selectedPort, 'android_ble', safeCommand)
      : undefined;
    return executeDirect('BLE NUS', async () => ({
      ok: true,
      output: await bleService.sendAndAwaitReply(safeCommand, timeoutMs, nativeNonce),
    }));
  }
  return null;
}

export interface UsePicoDiagnosticsOptions {
  selectedPort: string;
  ssot: HardwareSsotSpec | null;
  onLog?: (
    level: SerialLogEntry['level'],
    source: SerialLogEntry['source'],
    message: string,
  ) => void;
  onTelemetryUpdate?: (result: PicoDiagnosticResult) => void;
}

/**
 * Granular Diagnostic Studio ViewModel:
 * Executes any firmware CLI command (`PINCHECK`, `BUSDIAG`, `SNIFF`, `DUMP`, `CFI`, `BOOTCAP`, `FMU*`)
 * transparently across Desktop USB CDC, Android USB-C OTG, and Bluetooth LE NUS.
 */
export function usePicoDiagnostics({
  selectedPort,
  ssot,
  onLog,
  onTelemetryUpdate,
}: UsePicoDiagnosticsOptions) {
  const activeStore = useActiveAppStore();
  const [history, setHistory] = useState<PicoDiagnosticResult[]>([]);
  const [latestResult, setLatestResult] = useState<PicoDiagnosticResult | null>(null);
  const [runningCommandId, setRunningCommandId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [selectedCategory, setSelectedCategory] = useState<PicoCommandCategory>('electrical');

  useEffect(
    () =>
      registerAsyncSubscriptions([
        () =>
          subscribePicoDiagnosticResult((payload) => {
            if (!payload || !payload.command_id) return;
            setLatestResult(payload);
            updatePicoSessionDiagnostic(payload, activeStore);
            setHistory((prev) => [payload, ...prev].slice(0, PICO_DIAGNOSTIC_HISTORY_CAP));
            onTelemetryUpdate?.(payload);
          }),
      ]),
    [activeStore, onTelemetryUpdate],
  );

  const commitDiagnosticResult = useCallback(
    (result: PicoDiagnosticResult, logReply = false): PicoDiagnosticResult => {
      setLatestResult(result);
      updatePicoSessionDiagnostic(result, activeStore);
      setHistory((prev) => {
        if (prev[0]?.raw_command === result.raw_command && prev[0]?.elapsed_ms === result.elapsed_ms) {
          return prev;
        }
        return [result, ...prev].slice(0, PICO_DIAGNOSTIC_HISTORY_CAP);
      });
      if (logReply) {
        onLog?.(result.success ? 'rx' : 'error', 'PICO', result.summary);
      }
      onTelemetryUpdate?.(result);
      return result;
    },
    [activeStore, onLog, onTelemetryUpdate],
  );

  const executeCommand = useCallback(
    async (commandId: string, arg?: string): Promise<PicoDiagnosticResult | null> => {
      const norm = commandId.trim().toUpperCase();
      const spec = ssot?.pico_commands.find((c) => c.id === norm);
      const cleanArg = arg?.trim() ? arg.trim() : undefined;
      const rawCommand = cleanArg ? `${norm} ${cleanArg}` : norm;
      const timeoutMs = spec?.timeout_ms ?? PICO_DIAGNOSTIC_DEFAULT_TIMEOUT_MS;

      setRunningCommandId(norm);
      updatePicoSessionRunningCommand(norm, activeStore);
      setError(null);

      try {
        const guarded = guardPicoClientCommand(rawCommand);
        if (!guarded.ok) {
          setError(guarded.errorMessage);
          throw new Error(guarded.errorMessage);
        }
        const safeCommand = guarded.command;

        const executeDirect = async (
          transportTag: string,
          runTransport: () => Promise<{ ok: boolean; output: string }>,
        ): Promise<PicoDiagnosticResult> => {
          onLog?.('tx', 'HOST', `> [${transportTag}] ${safeCommand}`);
          const started = performance.now();
          const reply = await runTransport();
          const elapsed = Math.round(performance.now() - started);
          const rawParsed = await parsePicoDiagnosticOutput(
            norm,
            safeCommand,
            reply.output,
            elapsed,
          ).catch(() => parseDiagnosticOutput(norm, safeCommand, reply.output, elapsed));
          const parsed: PicoDiagnosticResult = reply.ok
            ? rawParsed
            : { ...rawParsed, success: false };
          if (parsed.success && norm === 'DUMP') {
            void ingestP7501DumpOutput(
              reply.output,
              transportTag,
              selectedPort,
              undefined,
              activeStore,
            ).catch(() => {});
          }
          return commitDiagnosticResult(parsed, true);
        };

        const mobileHandled = await dispatchDirectMobileDiagnostic(
          selectedPort,
          safeCommand,
          timeoutMs,
          executeDirect,
        );
        if (mobileHandled !== null) {
          return mobileHandled;
        }

        if (!selectedPort) {
          const msg = translate('errors.pico.noDiagnosticProbe');
          setError(msg);
          throw new Error(msg);
        }

        const result = interactivePicoCommandRequiresNonce(safeCommand)
          ? await executePicoDiagnostic(
              selectedPort,
              norm,
              cleanArg ?? null,
              await mintCanonicalOperationNonce(
                'nor_write',
                extractCanonicalPortTarget(selectedPort),
                'pico_diag',
                safeCommand,
              ),
            )
          : await executePicoDiagnostic(selectedPort, norm, cleanArg ?? null);
        if (norm === 'DUMP' && result.success && result.raw_output) {
          await ingestP7501DumpOutput(
            result.raw_output,
            'DESKTOP_CDC',
            selectedPort,
            undefined,
            activeStore,
          );
        }
        return commitDiagnosticResult(result);
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        setError(msg);
        onLog?.(
          'error',
          'HOST',
          translate('errors.pico.diagnosticFailed', { cmd: rawCommand, reason: msg }),
        );
        return null;
      } finally {
        setRunningCommandId(null);
        updatePicoSessionRunningCommand(null, activeStore);
      }
    },
    [activeStore, selectedPort, ssot, onLog, commitDiagnosticResult],
  );

  const clearHistory = useCallback(() => {
    setHistory([]);
    setLatestResult(null);
    setError(null);
  }, []);

  return {
    history,
    latestResult,
    runningCommandId,
    isExecuting: runningCommandId !== null,
    isLoading: runningCommandId !== null,
    error,
    selectedCategory,
    setSelectedCategory,
    executeCommand,
    clearHistory,
  };
}
