import { describe, expect, it, vi } from 'vitest';
import { registerAsyncSubscriptions } from './subscription';

function createDeferred<T>() {
  const handlers: { resolve?: (value: T) => void } = {};
  const promise = new Promise<T>((resolve) => {
    Object.assign(handlers, { resolve });
  });
  return {
    promise,
    resolve: (value: T) => {
      handlers.resolve?.(value);
    },
  };
}

describe('registerAsyncSubscriptions', () => {
  it('invokes each unlisten callback exactly once when cleanup runs before promises settle', async () => {
    const d1 = createDeferred<() => void>();
    const d2 = createDeferred<() => void>();
    const unsub1 = vi.fn();
    const unsub2 = vi.fn();

    const cleanup = registerAsyncSubscriptions([() => d1.promise, () => d2.promise]);

    cleanup();
    cleanup();

    d1.resolve(unsub1);
    d2.resolve(unsub2);

    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();

    expect(unsub1).toHaveBeenCalledTimes(1);
    expect(unsub2).toHaveBeenCalledTimes(1);
  });

  it('invokes each unlisten callback exactly once when cleanup runs after promises settle', async () => {
    const unsub1 = vi.fn();
    const unsub2 = vi.fn();

    const cleanup = registerAsyncSubscriptions([
      async () => unsub1,
      async () => unsub2,
    ]);

    await Promise.resolve();
    await Promise.resolve();

    cleanup();
    cleanup();

    await Promise.resolve();
    await Promise.resolve();

    expect(unsub1).toHaveBeenCalledTimes(1);
    expect(unsub2).toHaveBeenCalledTimes(1);
  });
});
