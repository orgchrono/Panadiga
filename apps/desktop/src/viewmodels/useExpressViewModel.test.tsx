import { describe, expect, it, vi, beforeEach } from 'vitest';
import { act, renderHook } from '@testing-library/react';
import { ToastProvider } from '@/context/ToastContext';
import { WorkbenchModeProvider } from '@/context/WorkbenchModeContext';
import * as pipelineService from '@/services/pipelineService';
import { setGlobalLocale } from '@/i18n/useTranslation';
import { store } from '@/store';
import { resetWorkbenchPreferences } from '@/store/slices/workbenchSlice';
import { useExpressViewModel } from './useExpressViewModel';

const wrapper: React.FC<{ readonly children: React.ReactNode }> = ({ children }) => (
  <WorkbenchModeProvider>
    <ToastProvider>{children}</ToastProvider>
  </WorkbenchModeProvider>
);

describe('useExpressViewModel A6 live NOR safety gate', () => {
  beforeEach(() => {
    window.localStorage.clear();
    setGlobalLocale('en-US');
    store.dispatch(resetWorkbenchPreferences());
    vi.restoreAllMocks();
  });

  it('requires non-empty Pico port and opens JIT safety sheet before liveUpperNor repair', async () => {
    const bgoSpy = vi.spyOn(pipelineService, 'picoEh55BgoRepair');
    const { result } = renderHook(() => useExpressViewModel(vi.fn()), { wrapper });

    act(() => {
      result.current.setNorSourceMode('pico');
      result.current.setPicoPortInput('');
    });
    await act(async () => {
      await result.current.executeNorSafeRepair(true);
    });
    expect(result.current.norError).toBeTruthy();
    expect(result.current.safetySheetOpen).toBe(false);
    expect(bgoSpy).not.toHaveBeenCalled();

    act(() => {
      result.current.setPicoPortInput('COM10');
    });
    await act(async () => {
      await result.current.executeNorSafeRepair(true);
    });
    expect(result.current.safetySheetOpen).toBe(true);
    expect(bgoSpy).not.toHaveBeenCalled();
  });
});
