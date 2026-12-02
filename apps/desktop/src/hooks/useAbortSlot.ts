import { useCallback, useEffect, useMemo, useState } from 'react';
import { createDisposableSet } from '@/utils/disposableRegistry';

/**
 * Manages a cancellable `AbortController` slot without `useRef(new Set())` mutations,
 * cancelling any previously active controller on re-acquire or component unmount.
 */
export function useAbortSlot() {
  const [controllers] = useState(() =>
    createDisposableSet<AbortController>(ctrl => ctrl.abort()),
  );

  const abortAll = useCallback(() => {
    controllers.disposeAll();
  }, [controllers]);

  const acquire = useCallback((): AbortController => {
    abortAll();
    const controller = new AbortController();
    controllers.track(controller);
    return controller;
  }, [abortAll, controllers]);

  const release = useCallback(
    (controller: AbortController) => {
      controllers.untrack(controller);
    },
    [controllers],
  );

  useEffect(() => abortAll, [abortAll]);

  return useMemo(() => ({ acquire, abortAll, release }), [acquire, abortAll, release]);
}
