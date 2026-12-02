/**
 * @file bleReplyWaiter.ts
 * @brief Async NUS BLE reply accumulator factory with synchronous-unsubscribe race guard.
 */

import { translate } from '@/i18n/useTranslation';
import { isBleReplyComplete, type BleDataCallback } from './bleGattCodec';

async function executeAfter<T>(prior: Promise<void>, task: () => Promise<T>): Promise<T> {
  await prior;
  return task();
}

async function settleSilently(operation: Promise<unknown>): Promise<void> {
  try {
    await operation;
  } catch {
    // Caller receives rejection from `operation`; keep queue unblocked for next task.
  }
}

/** Closure-scoped FIFO async serializer ensuring BLE GATT writes/replies never interleave. */
export function createSerializedBleReplyQueue(): <T>(task: () => Promise<T>) => Promise<T> {
  let pendingChain: Promise<void> = Promise.resolve();
  return <T>(task: () => Promise<T>): Promise<T> => {
    const next = executeAfter(pendingChain, task);
    pendingChain = settleSilently(next);
    return next;
  };
}

export function createBleReplyWaiter(
  onReceive: (callback: BleDataCallback) => () => void,
  send: (message: string) => Promise<void>,
  command: string,
  effectiveTimeoutMs: number,
  signal?: AbortSignal,
): Promise<string> {
  if (signal?.aborted) {
    return Promise.reject(new Error(translate('errors.ble.channelNotConnected')));
  }

  let buffer = '';
  let detachRx: (() => void) | null = null;
  let detachAbort: (() => void) | null = null;
  let timer: ReturnType<typeof setTimeout> | null = null;
  let settled = false;

  return new Promise<string>((resolve, reject) => {
    const cleanupWaiter = () => {
      if (timer !== null) {
        clearTimeout(timer);
        timer = null;
      }
      detachRx?.();
      detachRx = null;
      detachAbort?.();
      detachAbort = null;
    };

    const rejectOnce = (err: unknown) => {
      if (settled) return;
      settled = true;
      cleanupWaiter();
      reject(err instanceof Error ? err : new Error(String(err)));
    };

    const settle = (result: string) => {
      if (settled) return;
      settled = true;
      cleanupWaiter();
      resolve(result);
    };

    const onAbort = () => {
      rejectOnce(new Error(translate('errors.ble.channelNotConnected')));
    };

    if (signal) {
      signal.addEventListener('abort', onAbort, { once: true });
      detachAbort = () => {
        signal.removeEventListener('abort', onAbort);
      };
    }

    timer = setTimeout(() => {
      if (settled) return;
      settled = true;
      cleanupWaiter();
      const collected = buffer.trim();
      if (collected.length === 0) {
        reject(
          new Error(
            translate('errors.ble.nusTimeout', {
              timeoutMs: effectiveTimeoutMs,
              command,
            }),
          ),
        );
        return;
      }
      resolve(collected);
    }, effectiveTimeoutMs);

    try {
      const off = onReceive((chunk) => {
        if (settled) return;
        buffer = `${buffer}${chunk}`;
        if (isBleReplyComplete(buffer)) {
          settle(buffer.trim());
        }
      });
      if (settled) {
        off();
      } else {
        detachRx = off;
      }
    } catch (err: unknown) {
      rejectOnce(err);
      return;
    }

    try {
      void Promise.resolve(send(command)).catch(rejectOnce);
    } catch (err: unknown) {
      rejectOnce(err);
    }
  });
}
