import { useCallback, useEffect, useState } from 'react';
import { createDisposableSet } from '@/utils/disposableRegistry';

/**
 * Manages scheduled `setTimeout` handles within a component or ViewModel and cancels
 * any pending timers automatically upon unmount so detached callbacks never leak state updates.
 */
export function useManagedTimeouts() {
  const [handles] = useState(() =>
    createDisposableSet<ReturnType<typeof setTimeout>>(clearTimeout),
  );

  const clearAllTimeouts = useCallback(() => {
    handles.disposeAll();
  }, [handles]);

  const scheduleTimeout = useCallback(
    (callback: () => void, delayMs: number): ReturnType<typeof setTimeout> => {
      const handle = setTimeout(() => {
        handles.untrack(handle);
        callback();
      }, delayMs);
      handles.track(handle);
      return handle;
    },
    [handles],
  );

  const cancelTimeout = useCallback(
    (handle: ReturnType<typeof setTimeout> | null) => {
      if (handle === null) return;
      clearTimeout(handle);
      handles.untrack(handle);
    },
    [handles],
  );

  useEffect(() => clearAllTimeouts, [clearAllTimeouts]);

  return { scheduleTimeout, cancelTimeout, clearAllTimeouts };
}

/**
 * Declarative boolean flag that automatically resets to `false` after `durationMs`
 * without requiring manual `useRef` handle mutations in consumer components.
 */
export function useTransientFlag(durationMs: number) {
  const [active, setActive] = useState(false);
  const { scheduleTimeout, clearAllTimeouts } = useManagedTimeouts();

  const trigger = useCallback(() => {
    clearAllTimeouts();
    setActive(true);
    scheduleTimeout(() => setActive(false), durationMs);
  }, [clearAllTimeouts, durationMs, scheduleTimeout]);

  const reset = useCallback(() => {
    clearAllTimeouts();
    setActive(false);
  }, [clearAllTimeouts]);

  return { active, trigger, reset };
}
