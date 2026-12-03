/**
 * IPC Communication & Reactive Event Stream Transport for Panasonic DIGA Suite
 * Single Responsibility: Wraps @tauri-apps/api/core and @tauri-apps/api/event
 * with Zod runtime boundary validation and an injected test IPC bridge restricted to dev/test harnesses.
 */

import { isTauri } from '@tauri-apps/api/core';
import type { z } from 'zod';
import { translate } from '@/i18n/useTranslation';
import { logger } from '@/utils/logger';
import { resolveTestIpcBridge, type PanadigaTestIpcBridge } from './hostBridge';
import { parseEventPayload, type PanadigaEventMap } from './ipcSchemas/eventSchemas';

export type { PanadigaEventMap, PanadigaTestIpcBridge };

export const isTauriEnvironment = (): boolean => isTauri();

export const hasTestIpcBridge = (): boolean => resolveTestIpcBridge() !== null;

function toCamelCaseKey(key: string): string {
  return key.replace(/_([a-z0-9])/g, (_, char: string) => char.toUpperCase());
}

/**
 * Normalizes argument dictionaries so that both camelCase (required by Tauri v2 IPC commands)
 * and snake_case (legacy/internal) keys are populated without mutating input objects.
 */
export function normalizeArgsForTauri(
  args?: Record<string, unknown>,
): Record<string, unknown> | undefined {
  if (!args) return undefined;
  return Object.fromEntries(
    Object.entries(args).flatMap(([key, value]) => {
      const camel = toCamelCaseKey(key);
      const originalPair: readonly [string, unknown] = [key, value];
      const camelPair: readonly [string, unknown] = [camel, value];
      return camel !== key ? [camelPair, originalPair] : [originalPair];
    }),
  );
}

/**
 * Raw unvalidated IPC transport wrapper retained internally for explicit validated callers.
 */
export async function invokeCommand<T>(
  cmd: string,
  args?: Record<string, unknown>,
): Promise<T> {
  const normalizedArgs = normalizeArgsForTauri(args);

  if (isTauri()) {
    const { invoke } = await import('@tauri-apps/api/core');
    return await invoke<T>(cmd, normalizedArgs);
  }

  const testBridge = resolveTestIpcBridge();
  if (testBridge) {
    return await testBridge.invoke<T>(cmd, normalizedArgs);
  }

  throw new Error(translate('errors.ipc.requiresTauri', { cmd }));
}

/**
 * Schema-validated IPC boundary wrapper failing closed on contract drift or corrupted payloads.
 */
export async function invokeCommandValidated<T>(
  cmd: string,
  schema: z.ZodType<T>,
  args?: Record<string, unknown>,
): Promise<T> {
  const raw = await invokeCommand<unknown>(cmd, args);
  const parsed = schema.safeParse(raw);
  if (!parsed.success) {
    const issue = parsed.error.issues[0];
    const pathLabel = issue?.path?.length ? `${issue.path.join('.')}: ` : '';
    const detail = `${pathLabel}${issue?.message ?? 'SCHEMA_MISMATCH'}`;
    logger.error('IPC', `IPC response validation failed for '${cmd}'`, detail);
    throw new Error(translate('errors.ipc.invalidPayload', { cmd, detail }));
  }
  return parsed.data;
}

type EventListenerRegistry = {
  readonly [K in keyof PanadigaEventMap]: Set<(payload: PanadigaEventMap[K]) => void>;
};

function createLocalEventBus() {
  const registry: EventListenerRegistry = {
    'unbrick://completed': new Set(),
    'nvram://cleaned': new Set(),
    'nvram://clean-progress': new Set(),
    'hdd://inspected': new Set(),
    'hdd://flash-progress': new Set(),
    'sd://flash-progress': new Set(),
    'dvd://burn-progress': new Set(),
    'nor://dump-progress': new Set(),
    'bgo://repair-progress': new Set(),
    'davis://probe-result': new Set(),
    'pico://telemetry': new Set(),
    'panadiga://bench-event': new Set(),
    'pico://nvram-live-capture': new Set(),
    'pico://diagnostic-result': new Set(),
    'pico://bridge-data': new Set(),
    'pico://serial-log': new Set(),
    'pico://ports-changed': new Set(),
  };

  const emit = <K extends keyof PanadigaEventMap>(
    eventName: K,
    payload: PanadigaEventMap[K],
  ): void => {
    registry[eventName].forEach(fn => {
      try {
        fn(payload);
      } catch (e) {
        logger.warn('IPC', `Error in local event handler for ${eventName}`, e);
      }
    });
  };

  const subscribe = <K extends keyof PanadigaEventMap>(
    eventName: K,
    handler: (payload: PanadigaEventMap[K]) => void,
  ): (() => void) => {
    const channel = registry[eventName];
    channel.add(handler);
    return () => {
      channel.delete(handler);
    };
  };

  return Object.freeze({ emit, subscribe });
}

const localEventBus = createLocalEventBus();

/**
 * Dispatches an event across the frontend subscriber network.
 */
export function emitLocalEvent<K extends keyof PanadigaEventMap>(
  eventName: K,
  payload: PanadigaEventMap[K],
): void {
  localEventBus.emit(eventName, payload);
}

async function subscribeExternalEvent<K extends keyof PanadigaEventMap>(
  eventName: K,
  handler: (payload: PanadigaEventMap[K]) => void,
): Promise<() => void> {
  const dispatchValidated = (rawPayload: unknown): void => {
    const checked = parseEventPayload(eventName, rawPayload);
    if (!checked.success) {
      logger.warn('IPC', `Dropped malformed event payload on ${String(eventName)}`, checked.detail);
      return;
    }
    handler(checked.data);
  };

  if (!isTauri()) {
    const testBridge = resolveTestIpcBridge();
    if (testBridge) {
      return await testBridge.listen<unknown>(eventName, dispatchValidated);
    }
    return () => {};
  }

  try {
    const { listen } = await import('@tauri-apps/api/event');
    return await listen<unknown>(eventName, event => {
      dispatchValidated(event.payload);
    });
  } catch (err) {
    logger.warn('IPC', `Failed registering Tauri event listener for ${eventName}`, err);
    return () => {};
  }
}

/**
 * Reactive Event Stream Listener for Tauri & Web Environments.
 */
export async function listenEvent<K extends keyof PanadigaEventMap>(
  eventName: K,
  handler: (payload: PanadigaEventMap[K]) => void,
): Promise<() => void> {
  const unlistenLocal = localEventBus.subscribe(eventName, handler);
  const unlistenExternal = await subscribeExternalEvent(eventName, handler);
  return () => {
    unlistenLocal();
    unlistenExternal();
  };
}
