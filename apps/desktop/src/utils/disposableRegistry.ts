/**
 * @file utils/disposableRegistry.ts
 * @brief Closed functional handle registries for React timers and AbortControllers without `useRef(new Set/Map)`.
 */

export interface DisposableSet<T> {
  readonly track: (item: T) => void;
  readonly untrack: (item: T) => void;
  readonly disposeAll: () => void;
}

export interface DisposableMap<K, V> {
  readonly track: (key: K, value: V) => void;
  readonly take: (key: K) => V | undefined;
  readonly disposeAll: (onDispose: (value: V, key: K) => void) => void;
}

/** Create a closed immutable-array registry for disposable handles such as timers or AbortControllers. */
export function createDisposableSet<T>(dispose: (item: T) => void): DisposableSet<T> {
  let items: readonly T[] = [];
  return {
    track(item: T) {
      if (!items.includes(item)) {
        items = [...items, item];
      }
    },
    untrack(item: T) {
      items = items.filter(entry => entry !== item);
    },
    disposeAll() {
      const snapshot = items;
      items = [];
      snapshot.forEach(dispose);
    },
  };
}

/** Create a closed immutable-array key/value registry for keyed timers. */
export function createDisposableMap<K, V>(
  onReplace?: (oldValue: V, key: K) => void,
): DisposableMap<K, V> {
  let entries: readonly (readonly [K, V])[] = [];
  return {
    track(key: K, value: V) {
      const existing = entries.find(([existingKey]) => existingKey === key);
      if (existing !== undefined && existing[1] !== value) {
        onReplace?.(existing[1], key);
      }
      entries = [...entries.filter(([existingKey]) => existingKey !== key), [key, value]];
    },
    take(key: K): V | undefined {
      const found = entries.find(([existingKey]) => existingKey === key);
      if (found === undefined) {
        return undefined;
      }
      entries = entries.filter(([existingKey]) => existingKey !== key);
      return found[1];
    },
    disposeAll(onDispose: (value: V, key: K) => void) {
      const snapshot = entries;
      entries = [];
      snapshot.forEach(([key, value]) => onDispose(value, key));
    },
  };
}
