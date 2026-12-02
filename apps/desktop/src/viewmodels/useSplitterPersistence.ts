import { useCallback, useMemo } from 'react';
import {
  readSplitterPercent,
  writeSplitterPercent,
  type SplitterStorageKey,
} from '@/store/storage';

/**
 * MVVM ViewModel hook bridging typed layout splitter persistence in `@/store/storage`
 * to presentational views without leaking `localStorage` into `hooks/` or `components/`.
 */
export function useSplitterPersistence(
  key: SplitterStorageKey,
  defaultPercent: number,
): {
  readonly initialLeftPercent: number;
  readonly onLeftPercentChange: (percent: number) => void;
} {
  const initialLeftPercent = useMemo(
    () => readSplitterPercent(key) ?? defaultPercent,
    [defaultPercent, key],
  );
  const onLeftPercentChange = useCallback(
    (percent: number) => {
      writeSplitterPercent(key, percent);
    },
    [key],
  );
  return { initialLeftPercent, onLeftPercentChange };
}
