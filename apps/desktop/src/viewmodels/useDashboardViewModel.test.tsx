import { act, renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import type { SystemOverview } from '@/models';
import * as systemService from '@/services/systemService';
import { useDashboardViewModel } from './useDashboardViewModel';

function createDeferred<T>() {
  const handlers: { resolve?: (value: T) => void; reject?: (err: unknown) => void } = {};
  const promise = new Promise<T>((resolve, reject) => {
    Object.assign(handlers, { resolve, reject });
  });
  return {
    promise,
    resolve: (value: T) => {
      handlers.resolve?.(value);
    },
    reject: (err: unknown) => {
      handlers.reject?.(err);
    },
  };
}

describe('useDashboardViewModel', () => {
  it('aborts in-flight fetch on unmount before resolving without updating error or loading', async () => {
    const deferred = createDeferred<SystemOverview>();
    const spy = vi.spyOn(systemService, 'fetchSystemOverview').mockReturnValueOnce(deferred.promise);
    const consoleErrSpy = vi.spyOn(console, 'error').mockImplementation(() => {});

    const { result, unmount } = renderHook(() => useDashboardViewModel());

    await waitFor(() => {
      expect(spy).toHaveBeenCalledTimes(1);
    });
    expect(result.current.loading).toBe(true);

    unmount();

    await act(async () => {
      deferred.reject(new Error('late failure after unmount'));
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(result.current.overview).toBeNull();
    expect(result.current.error).toBeNull();
    expect(consoleErrSpy).not.toHaveBeenCalled();

    spy.mockRestore();
    consoleErrSpy.mockRestore();
  });

  it('populates overview on successful fetch', async () => {
    const overview: SystemOverview = {
      product_model: 'DMR-EH55',
      soc_processor: 'MN103S',
      core_architecture: 'AM34',
      os_system: 'DigaOS',
      flash_rom: 'S29JL064H',
      hdd_specs: '200 GB',
      optical_drive: 'Matshita R6-MV4',
      debug_port: 'P7501 115200 8N1',
      error_code: 'U99',
      error_description: 'NVRAM Fault',
      firmware_version: 'ver0.61',
      binaries: [],
    };
    const spy = vi.spyOn(systemService, 'fetchSystemOverview').mockResolvedValueOnce(overview);

    const { result } = renderHook(() => useDashboardViewModel());

    await waitFor(() => {
      expect(result.current.loading).toBe(false);
    });
    expect(result.current.overview).toEqual(overview);
    expect(result.current.error).toBeNull();

    spy.mockRestore();
  });
});
