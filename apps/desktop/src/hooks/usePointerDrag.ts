import { useEffect } from 'react';

/**
 * Attaches window-level pointer drag listeners only while `active` is true,
 * isolating DOM global subscriptions outside presentational components.
 */
export function useWindowPointerDrag(
  active: boolean,
  onMove: (event: PointerEvent) => void,
  onEnd: () => void,
): void {
  useEffect(() => {
    if (!active || typeof window === 'undefined') return undefined;
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onEnd);
    window.addEventListener('pointercancel', onEnd);
    return () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onEnd);
      window.removeEventListener('pointercancel', onEnd);
    };
  }, [active, onEnd, onMove]);
}

/**
 * Subscribes a simple window `pointerup` / `pointercancel` listener while pointer capture is active.
 */
export function useWindowPointerUp(onPointerUp: () => void): void {
  useEffect(() => {
    if (typeof window === 'undefined') return undefined;
    window.addEventListener('pointerup', onPointerUp);
    window.addEventListener('pointercancel', onPointerUp);
    return () => {
      window.removeEventListener('pointerup', onPointerUp);
      window.removeEventListener('pointercancel', onPointerUp);
    };
  }, [onPointerUp]);
}
