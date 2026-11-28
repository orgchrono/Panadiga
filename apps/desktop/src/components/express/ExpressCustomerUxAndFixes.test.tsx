import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { toast } from 'sonner';
import { LeftCommandDock } from '@/components/ui/workbench-left-dock';
import { ToastProvider } from '@/context/ToastContext';
import { WorkbenchModeProvider } from '@/context/WorkbenchModeContext';
import { setGlobalLocale } from '@/i18n/useTranslation';
import * as picoService from '@/services/picoService';
import * as storageCryptoService from '@/services/storageCryptoService';
import { store } from '@/store';
import { enqueuePicoCommandRequest, requestPicoBenchSection } from '@/store/picoSessionBridge';
import { setPicoSectionFilter, setPicoSessionPort } from '@/store/slices/picoSessionSlice';
import { resetWorkbenchPreferences } from '@/store/slices/workbenchSlice';
import { handleMockCommand, subscribeMockEventStream } from '@/test/mocks/mockDispatcher';
import { buildMockPicoStatus, mockPicoState } from '@/test/mocks/mockPicoFixtures';
import { installTestIpcBridge } from '@/test/mocks/testHostBridges';
import { usePicoBenchViewModel } from '@/viewmodels/usePicoBenchViewModel';
import { ExpressView } from '@/views/ExpressView';

const STANDBY_LOW_VDD_VOLTS = 0.42;
const DIRTY_NVRAM_BYTES = 64;

const ZeroPortQueueHarness: React.FC = () => {
  const vm = usePicoBenchViewModel();
  return <div data-testid="harness-section">{vm.sectionFilter}</div>;
};

function restoreDefaultBridge() {
  installTestIpcBridge({
    invoke: handleMockCommand,
    listen: subscribeMockEventStream,
  });
}

function renderExpressWithSpy() {
  const invokeSpy = vi.fn((cmd: string, args?: Record<string, unknown>) => {
    void cmd;
    void args;
  });
  installTestIpcBridge({
    invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
      invokeSpy(cmd, args);
      return handleMockCommand<T>(cmd, args);
    },
    listen: subscribeMockEventStream,
  });
  render(
    <WorkbenchModeProvider>
      <ToastProvider>
        <ExpressView onEnterEngineering={vi.fn()} />
      </ToastProvider>
    </WorkbenchModeProvider>,
  );
  return invokeSpy;
}

describe('Express Customer UX, 1-Click Self-Test, Guided Setup & React/IPC Bug Fixes', () => {
  beforeEach(() => {
    window.localStorage.clear();
    setGlobalLocale('en-US');
    store.dispatch(resetWorkbenchPreferences());
    store.dispatch(setPicoSectionFilter('all'));
    store.dispatch(setPicoSessionPort(''));
    mockPicoState.setConnection(false, '');
    restoreDefaultBridge();
  });

  afterEach(() => {
    mockPicoState.setConnection(false, '');
    restoreDefaultBridge();
    vi.restoreAllMocks();
  });

  it('toggles ExpressHeader font scale & theme, navigates via Symptom Assistant, and executes Guided TV/TBC + Safe HDD setup', async () => {
    const invokeSpy = renderExpressWithSpy();

    fireEvent.click(screen.getByTestId('express-font-scale-toggle'));
    expect(store.getState().workbench.accessibility.fontScale).toBe('large');

    fireEvent.click(screen.getByTestId('express-theme-toggle'));
    expect(store.getState().workbench.accessibility.theme).toBe('daylight-bench');

    fireEvent.click(screen.getByTestId('express-symptom-tv-hdd'));
    expect(await screen.findByTestId('express-mission-guided')).toBeTruthy();

    const tvSelect = screen.getByTestId('express-guided-tv-standard-select');
    expect(tvSelect).toHaveProperty('value', 'pal_m');

    fireEvent.click(screen.getByTestId('express-guided-tv-inspect-btn'));
    expect((await screen.findByTestId('express-guided-tv-audit')).textContent).toContain('br_pal_m_r4');

    fireEvent.click(screen.getByTestId('express-guided-tv-apply-btn'));
    expect((await screen.findByTestId('express-guided-tv-success')).textContent).toContain('Checklist Only');
    expect(invokeSpy).toHaveBeenCalledWith(
      'apply_main_tbc_bypasses_command',
      expect.objectContaining({
        request: expect.objectContaining({
          tvStandard: 'pal_m',
          confirmToken: 'APPLY_MAIN_TBC_COW',
        }),
      }),
    );

    fireEvent.change(screen.getByTestId('express-guided-main-path-input'), {
      target: { value: 'firmware_and_images/extracted_partitions/hdd_partition_firmware_0x02000000.bin' },
    });
    fireEvent.click(screen.getByTestId('express-guided-tv-apply-btn'));
    await waitFor(() => {
      expect(screen.getByTestId('express-guided-tv-success').textContent).toContain('MAIN3410PQ_GUIDED_TBC.bin');
    });
    expect(invokeSpy).toHaveBeenCalledWith(
      'apply_main_tbc_bypasses_command',
      expect.objectContaining({
        request: expect.objectContaining({
          inputMainPath: 'firmware_and_images/extracted_partitions/hdd_partition_firmware_0x02000000.bin',
          outputMainPath: 'unbrick_out/MAIN3410PQ_GUIDED_TBC.bin',
          tvStandard: 'pal_m',
          confirmToken: 'APPLY_MAIN_TBC_COW',
        }),
      }),
    );

    const flashBtn = screen.getByTestId('express-guided-hdd-flash-btn');
    expect(flashBtn).toHaveProperty('disabled', true);
    fireEvent.change(screen.getByTestId('express-guided-hdd-confirm-input'), {
      target: { value: 'CONFIRM-PhysicalDrive2' },
    });
    expect(flashBtn).toHaveProperty('disabled', false);
    fireEvent.click(flashBtn);

    expect(await screen.findByTestId('express-guided-hdd-success')).toBeTruthy();
    expect(invokeSpy).toHaveBeenCalledWith(
      'flash_eh55_hdd_safe_command',
      expect.objectContaining({
        request: expect.objectContaining({
          devicePath: '\\\\.\\PhysicalDrive2',
          confirmDiskModelToken: 'CONFIRM-PhysicalDrive2',
        }),
      }),
    );
  });

  it('runs 1-Click Self-Test and obeys Human-in-the-Loop Standby Gate when target is unpowered', async () => {
    vi.spyOn(picoService, 'listPicoSerialPorts').mockResolvedValue(['COM10']);
    const statusSpy = vi.spyOn(picoService, 'getPicoStatus').mockResolvedValue({
      ...buildMockPicoStatus('COM10'),
      connected: true,
      port: 'COM10',
      vdd_volts: STANDBY_LOW_VDD_VOLTS,
      target_powered: false,
      core_state: 'DISCONNECTED',
    });
    const invokeSpy = renderExpressWithSpy();

    fireEvent.click(screen.getByTestId('express-selftest-run-btn'));

    expect(await screen.findByTestId('express-selftest-standby-alert')).toBeTruthy();
    expect(screen.getByTestId('express-selftest-item-profiles')).toBeTruthy();
    expect(screen.getByTestId('express-selftest-item-emulator')).toBeTruthy();
    expect(screen.getByTestId('express-selftest-item-media')).toBeTruthy();
    expect(screen.getByTestId('express-selftest-item-probe')).toBeTruthy();

    expect(statusSpy).toHaveBeenCalledTimes(1);
    expect(invokeSpy).not.toHaveBeenCalledWith('pico_send_serial_command', expect.anything());
  });

  it('forwards local custom NOR path and Pico dump outputPath to analyze_flash_dump and clean_nvram', async () => {
    const origAnalyze = storageCryptoService.analyzeFlashDump;
    vi.spyOn(storageCryptoService, 'analyzeFlashDump').mockImplementation(async (inputPath) => {
      const report = await origAnalyze(inputPath);
      return { ...report, nvram_non_ff_bytes: DIRTY_NVRAM_BYTES };
    });
    const invokeSpy = renderExpressWithSpy();

    fireEvent.mouseDown(screen.getByTestId('express-tab-nor'));
    fireEvent.click(screen.getByTestId('express-tab-nor'));
    const pathInput = await screen.findByTestId('express-nor-local-path-input');
    fireEvent.change(pathInput, { target: { value: 'backups/custom_eh55.bin' } });

    fireEvent.click(screen.getByTestId('express-nor-inspect-btn'));
    await waitFor(() => {
      expect(invokeSpy).toHaveBeenCalledWith(
        'analyze_flash_dump',
        expect.objectContaining({ inputPath: 'backups/custom_eh55.bin' }),
      );
      expect(screen.getByTestId('express-nor-repair-btn')).toHaveProperty('disabled', false);
    });

    fireEvent.click(screen.getByTestId('express-nor-repair-btn'));
    await waitFor(() => {
      expect(invokeSpy).toHaveBeenCalledWith(
        'clean_nvram',
        expect.objectContaining({ inputPath: 'backups/custom_eh55.bin' }),
      );
    });

    fireEvent.click(screen.getByTestId('express-nor-source-pico'));
    fireEvent.click(screen.getByTestId('express-nor-inspect-btn'));
    fireEvent.click(await screen.findByTestId('pico-safety-sheet-checkbox'));
    fireEvent.click(screen.getByTestId('pico-safety-sheet-confirm-btn'));

    await waitFor(() => {
      expect(invokeSpy).toHaveBeenCalledWith(
        'analyze_flash_dump',
        expect.objectContaining({
          inputPath: 'backups/eh55_nor_dump_auto.bin',
        }),
      );
    });
  });

  it('wires LeftCommandDock SC0/GDB section filters and emits warning toast when queued command has zero COM ports', async () => {
    const warnSpy = vi.spyOn(toast, 'warning');
    vi.spyOn(picoService, 'listPicoSerialPorts').mockResolvedValue([]);

    render(
      <ToastProvider>
        <LeftCommandDock
          open
          onClose={vi.fn()}
          onRunCommand={vi.fn()}
          onOpenPicoBench={vi.fn()}
          onOpenSc0Bridge={() => requestPicoBenchSection('bridge')}
          onOpenGdbServer={() => requestPicoBenchSection('gdb')}
        />
        <ZeroPortQueueHarness />
      </ToastProvider>,
    );

    fireEvent.click(screen.getByTestId('left-dock-open-sc0'));
    expect(screen.getByTestId('harness-section').textContent).toBe('bridge');

    fireEvent.click(screen.getByTestId('left-dock-open-gdb'));
    expect(screen.getByTestId('harness-section').textContent).toBe('gdb');

    await act(async () => {
      enqueuePicoCommandRequest('PINCHECK');
    });
    await waitFor(() => {
      expect(store.getState().picoSession.queuedCommandRequest).toBeNull();
      expect(warnSpy).toHaveBeenCalled();
    });
  });
});
