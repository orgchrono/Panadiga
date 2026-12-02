import { describe, it, expect, vi, beforeEach } from 'vitest';
import { renderHook, act, waitFor } from '@testing-library/react';
import { useGdbBridge } from './useGdbBridge';

async function mountReadyGdbBridge() {
  const onLog = vi.fn();
  const rendered = renderHook(() => useGdbBridge({ selectedPort: 'COM5', onLog }));
  await waitFor(() => {
    expect(rendered.result.current.gdbStatus).not.toBeNull();
  });
  return { ...rendered, onLog };
}

describe('useGdbBridge ViewModel', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it('initializes with default status and exposes bridge actions', async () => {
    const { result, unmount } = await mountReadyGdbBridge();

    expect(result.current.state.status).toBe('stopped');
    expect(result.current.gdbStatus?.running).toBe(false);
    expect(result.current.isGdbStarting).toBe(false);
    expect(typeof result.current.startGdbServer).toBe('function');
    expect(typeof result.current.stopGdbServer).toBe('function');
    expect(typeof result.current.launchTool).toBe('function');
    unmount();
  });

  it('triggers onLog and state transitions when starting and stopping GDB server', async () => {
    const { result, unmount, onLog } = await mountReadyGdbBridge();

    await act(async () => {
      await result.current.startGdbServer('127.0.0.1:3333');
    });

    expect(result.current.state.status).toBe('running');
    expect(onLog).toHaveBeenCalledWith(
      'info',
      'HOST',
      expect.stringMatching(/Starting GDB RSP Bridge|Iniciando Servidor Ponte GDB RSP/),
    );

    await act(async () => {
      await result.current.stopGdbServer();
    });

    expect(result.current.state.status).toBe('stopped');
    expect(onLog).toHaveBeenCalledWith(
      'warn',
      'HOST',
      expect.stringMatching(/Stopping GDB RSP Bridge|Finalizando Servidor Ponte GDB RSP/),
    );
    unmount();
  });
});
