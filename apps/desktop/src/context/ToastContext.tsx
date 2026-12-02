/**
 * @file context/ToastContext.tsx
 * @brief Redux-backed notification facade bridging Redux `toastSlice` with Sonner toasts.
 */

import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from 'react';
import { Toaster, toast as sonnerToast } from 'sonner';
import { useAppDispatch, useAppSelector } from '@/store/hooks';
import { clearToasts, dismissToast, enqueueToast } from '@/store/slices/toastSlice';
import type { ToastItem, ToastType } from '@/types/workbench';
import { createDisposableMap } from '@/utils/disposableRegistry';
import { nextUniqueId } from '@/utils/idGenerator';

export type { ToastItem, ToastType };

interface ToastContextType {
  toasts: readonly ToastItem[];
  showToast: (toast: Omit<ToastItem, 'id'>) => void;
  removeToast: (id: string) => void;
}

interface ToastTimerRegistry {
  schedule: (id: string, durationMs: number, onExpire: () => void) => void;
  cancel: (id: string) => void;
}

const SONNER_DISPATCH: Record<
  ToastType,
  (title: string, opts: { id: string; description?: string; duration: number }) => string | number
> = {
  success: (title, opts) => sonnerToast.success(title, opts),
  error: (title, opts) => sonnerToast.error(title, opts),
  warning: (title, opts) => sonnerToast.warning(title, opts),
  info: (title, opts) => sonnerToast.info(title, opts),
};

const ToastTimerContext = createContext<ToastTimerRegistry | null>(null);

export const ToastProvider: React.FC<{ children: ReactNode }> = ({ children }) => {
  const dispatch = useAppDispatch();
  const activeTheme = useAppSelector(state => state.workbench.accessibility.theme);
  const [activeTimers] = useState(() =>
    createDisposableMap<string, ReturnType<typeof setTimeout>>((handle) => clearTimeout(handle)),
  );

  const cancel = useCallback(
    (id: string) => {
      const existing = activeTimers.take(id);
      if (existing !== undefined) {
        clearTimeout(existing);
      }
    },
    [activeTimers],
  );

  const schedule = useCallback(
    (id: string, durationMs: number, onExpire: () => void) => {
      cancel(id);
      const handle = setTimeout(() => {
        activeTimers.take(id);
        onExpire();
      }, durationMs);
      activeTimers.track(id, handle);
    },
    [activeTimers, cancel],
  );

  useEffect(
    () => () => {
      activeTimers.disposeAll((handle, id) => {
        clearTimeout(handle);
        sonnerToast.dismiss(id);
      });
      dispatch(clearToasts());
    },
    [activeTimers, dispatch],
  );

  const registry = useMemo<ToastTimerRegistry>(
    () => ({ schedule, cancel }),
    [schedule, cancel],
  );

  const isDaylight = activeTheme === 'daylight-bench';

  return (
    <ToastTimerContext.Provider value={registry}>
      {children}
      <Toaster
        theme={isDaylight ? 'light' : 'dark'}
        position="top-right"
        offset={64}
        richColors
        closeButton
        toastOptions={{
          className: isDaylight
            ? 'font-mono text-xs border border-slate-300 bg-white text-slate-900 shadow-lg'
            : 'font-mono text-xs border border-slate-800 bg-slate-950 text-slate-100 shadow-2xl',
        }}
      />
    </ToastTimerContext.Provider>
  );
};

export function useToast(): ToastContextType {
  const dispatch = useAppDispatch();
  const toasts = useAppSelector(state => state.toast.items);
  const timerRegistry = useContext(ToastTimerContext);

  const removeToast = useCallback(
    (id: string) => {
      timerRegistry?.cancel(id);
      sonnerToast.dismiss(id);
      dispatch(dismissToast(id));
    },
    [dispatch, timerRegistry],
  );

  const showToast = useCallback(
    ({ type, title, message, durationMs = 4000 }: Omit<ToastItem, 'id'>) => {
      const id = nextUniqueId('toast');
      const newToast: ToastItem = { id, type, title, message, durationMs };
      dispatch(enqueueToast(newToast));

      SONNER_DISPATCH[type](title, {
        id,
        description: message,
        duration: durationMs > 0 ? durationMs : Infinity,
      });

      if (durationMs > 0) {
        timerRegistry?.schedule(id, durationMs, () => {
          dispatch(dismissToast(id));
        });
      }
    },
    [dispatch, timerRegistry],
  );

  return { toasts, showToast, removeToast };
}
