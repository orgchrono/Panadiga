import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import * as sonner from 'sonner';
import { LeftCommandDock } from '@/components/ui/workbench-left-dock';
import { ToastProvider } from '@/context/ToastContext';
import { WorkbenchModeProvider } from '@/context/WorkbenchModeContext';
import { setGlobalLocale } from '@/i18n/useTranslation';
import * as picoService from '@/services/picoService';
import * as pipelineService from '@/services/pipelineService';
import * as storageCryptoService from '@/services/storageCryptoService';
import * as vaultService from '@/services/vaultService';
import { store } from '@/store';
import { enqueuePicoCommandRequest } from '@/store/picoSessionBridge';
import { setPicoSectionFilter, setPicoSessionPort } from '@/store/slices/picoSessionSlice';
import { setCurrentView } from '@/store/slices/shellSlice';
import { resetWorkbenchPreferences, setTheme } from '@/store/slices/workbenchSlice';
import { handleMockCommand, subscribeMockEventStream } from '@/test/mocks/mockDispatcher';
import { buildMockPicoStatus, mockPicoState } from '@/test/mocks/mockPicoFixtures';
import { installTestIpcBridge } from '@/test/mocks/testHostBridges';
import { runNorRepairMission } from '@/viewmodels/express/norAndU99MissionLogic';
import { usePicoBenchViewModel } from '@/viewmodels/usePicoBenchViewModel';
import { useStrictVaultViewModel } from '@/viewmodels/useStrictVaultViewModel';
import { useWorkbenchDocksViewModel } from '@/viewmodels/useWorkbenchDocksViewModel';
import { ExpressView } from '@/views/ExpressView';
import { HddStorageView } from '@/views/HddStorageView';

const STANDBY_LOW_VDD_VOLTS = 0.42;
const DIRTY_NVRAM_BYTES = 64;

const ZeroPortQueueHarness: React.FC = () => {
  const vm = usePicoBenchViewModel();
  return <div data-testid="harness-section">{vm.sectionFilter}</div>;
};

const WorkbenchDockHarness: React.FC = () => {
  const vm = useWorkbenchDocksViewModel();
  return (
    <LeftCommandDock
      open
      onClose={vi.fn()}
      onRunCommand={vi.fn()}
      onOpenPicoBench={() => vm.navigateAndFocusPicoSection('all')}
      onOpenSc0Bridge={() => vm.navigateAndFocusPicoSection('bridge')}
      onOpenGdbServer={() => vm.navigateAndFocusPicoSection('gdb')}
    />
  );
};

const StrictVaultProbeHarness: React.FC = () => {
  const vm = useStrictVaultViewModel('DMR-EH55');
  return <div data-testid="strict-burner-id">{vm.selectedBurnerId}</div>;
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
    store.dispatch(setCurrentView('dashboard'));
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
    expect((await screen.findByTestId('express-guided-tv-audit')).textContent).toContain(
      'Brazil — PAL-M (Region 4)',
    );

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
      'flash_composed_hdd_safe_command',
      expect.objectContaining({
        request: expect.objectContaining({
          devicePath: '\\\\.\\PhysicalDrive2',
          confirmDiskModelToken: 'CONFIRM-PhysicalDrive2',
          backupDir: 'unbrick_out/express_hdd_backup',
          applyDynamicCapacityUnlock: true,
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
    expect(invokeSpy).not.toHaveBeenCalledWith('pico_execute_diagnostic', expect.anything());
    expect(invokeSpy).not.toHaveBeenCalledWith('pico_connect_and_test', expect.anything());
  });

  it('enforces local NOR error on missing path/audit, exercises BGO repair on clean NVRAM, and forwards Pico dump outputPath to repair', async () => {
    await expect(
      runNorRepairMission({
        liveUpperNor: false,
        norSourceMode: 'local',
        portName: 'COM10',
        localNorPath: '',
        norAuditNvram: null,
        norDumpReport: null,
        onNvramUpdated: vi.fn(),
        onBgoUpdated: vi.fn(),
        onResult: vi.fn(),
        showToast: vi.fn(),
      }),
    ).rejects.toThrow(/NOR/i);

    vi.spyOn(picoService, 'listPicoSerialPorts').mockResolvedValue(['COM10']);
    const origAnalyze = storageCryptoService.analyzeFlashDump;
    vi.spyOn(storageCryptoService, 'analyzeFlashDump')
      .mockImplementationOnce(async (inputPath) => {
        const report = await origAnalyze(inputPath);
        return { ...report, nvram_non_ff_bytes: DIRTY_NVRAM_BYTES };
      })
      .mockImplementationOnce(async (inputPath) => {
        const report = await origAnalyze(inputPath);
        return { ...report, nvram_non_ff_bytes: 0 };
      });
    const invokeSpy = renderExpressWithSpy();
    const expectPathCall = (cmd: string, inputPath: string) =>
      waitFor(() => {
        expect(invokeSpy).toHaveBeenCalledWith(cmd, expect.objectContaining({ inputPath }));
      });

    fireEvent.mouseDown(screen.getByTestId('express-tab-nor'));
    fireEvent.click(screen.getByTestId('express-tab-nor'));
    const pathInput = await screen.findByTestId('express-nor-local-path-input');
    fireEvent.change(pathInput, { target: { value: 'backups/custom_eh55.bin' } });

    fireEvent.click(screen.getByTestId('express-nor-inspect-btn'));
    await expectPathCall('analyze_flash_dump', 'backups/custom_eh55.bin');
    expect(screen.getByTestId('express-nor-repair-btn')).toHaveProperty('disabled', false);

    fireEvent.click(screen.getByTestId('express-nor-repair-btn'));
    await expectPathCall('clean_nvram', 'backups/custom_eh55.bin');
    expect(await screen.findByTestId('express-nor-success')).toBeTruthy();

    fireEvent.change(pathInput, { target: { value: 'backups/clean_nvram_bgo.bin' } });
    fireEvent.click(screen.getByTestId('express-nor-inspect-btn'));
    await expectPathCall('analyze_flash_dump', 'backups/clean_nvram_bgo.bin');

    fireEvent.click(screen.getByTestId('express-nor-repair-btn'));
    await waitFor(() => {
      expect(invokeSpy).toHaveBeenCalledWith(
        'pico_eh55_bgo_repair_command',
        expect.objectContaining({
          request: expect.objectContaining({
            norPath: 'backups/clean_nvram_bgo.bin',
            dryRunOnly: true,
          }),
        }),
      );
      expect(screen.getByTestId('express-nor-repair-btn')).toHaveProperty('disabled', false);
    });

    fireEvent.click(screen.getByTestId('express-nor-source-pico'));
    fireEvent.click(screen.getByTestId('express-nor-inspect-btn'));
    fireEvent.click(await screen.findByTestId('pico-safety-sheet-checkbox'));
    fireEvent.click(screen.getByTestId('pico-safety-sheet-confirm-btn'));
    await expectPathCall('analyze_flash_dump', 'backups/eh55_nor_dump_auto.bin');

    fireEvent.click(screen.getByTestId('express-nor-repair-btn'));
    await expectPathCall('clean_nvram', 'backups/eh55_nor_dump_auto.bin');
  });

  it('wires LeftCommandDock through useWorkbenchDocksViewModel and emits warning toast when queued command has zero COM ports', async () => {
    const warnSpy = vi.spyOn(sonner.toast, 'warning');
    vi.spyOn(picoService, 'listPicoSerialPorts').mockResolvedValue([]);

    render(
      <ToastProvider>
        <WorkbenchDockHarness />
        <ZeroPortQueueHarness />
      </ToastProvider>,
    );

    const verifyDockSection = (testId: string, expectedSection: string) => {
      act(() => {
        store.dispatch(setCurrentView('dashboard'));
      });
      fireEvent.click(screen.getByTestId(testId));
      expect(screen.getByTestId('harness-section').textContent).toBe(expectedSection);
      expect(store.getState().shell.currentView).toBe('picobench');
    };

    verifyDockSection('left-dock-open-sc0', 'bridge');
    verifyDockSection('left-dock-open-gdb', 'gdb');

    await act(async () => {
      enqueuePicoCommandRequest('PINCHECK');
    });
    await waitFor(() => {
      expect(store.getState().picoSession.queuedCommandRequest).toBeNull();
      expect(warnSpy).toHaveBeenCalled();
    });
  });

  it('waits for cold-mount port discovery before executing a queued command on delayed COM port detection', async () => {
    const warnSpy = vi.spyOn(sonner.toast, 'warning');
    const pendingPorts: { resolve?: (ports: string[]) => void } = {};
    vi.spyOn(picoService, 'listPicoSerialPorts').mockImplementationOnce(
      () => new Promise<string[]>((resolve) => {
        pendingPorts.resolve = resolve;
      }),
    );
    const diagSpy = vi.spyOn(picoService, 'executePicoDiagnostic');

    render(
      <ToastProvider>
        <WorkbenchDockHarness />
        <ZeroPortQueueHarness />
      </ToastProvider>,
    );

    await act(async () => {
      enqueuePicoCommandRequest('PINCHECK');
    });

    expect(store.getState().picoSession.queuedCommandRequest?.commandId).toBe('PINCHECK');
    expect(warnSpy).not.toHaveBeenCalled();
    expect(diagSpy).not.toHaveBeenCalled();

    await act(async () => {
      pendingPorts.resolve?.(['COM10']);
    });

    await waitFor(() => {
      expect(store.getState().picoSession.queuedCommandRequest).toBeNull();
      expect(diagSpy).toHaveBeenCalledWith('COM10', 'PINCHECK', null);
    });
    expect(warnSpy).not.toHaveBeenCalled();
  });

  it('prevents mount double-fetch in StrictVault & HddStorage and uses high-contrast daylight toast', async () => {
    const mockReport = await storageCryptoService.inspectHddImage('');
    const customReport = {
      ...mockReport.report,
      image_path: 'firmware_and_images/custom_eh55_hdd.bin',
    };
    const inspectSpy = vi
      .spyOn(storageCryptoService, 'inspectHddImage')
      .mockResolvedValue({ ...mockReport, report: customReport });

    const profileCalls: string[] = [];
    installTestIpcBridge({
      invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
        if (cmd === 'get_resolved_model_profile_command') {
          profileCalls.push(cmd);
        }
        return handleMockCommand<T>(cmd, args);
      },
      listen: subscribeMockEventStream,
    });

    const { unmount } = render(
      <WorkbenchModeProvider>
        <ToastProvider>
          <StrictVaultProbeHarness />
          <HddStorageView />
        </ToastProvider>
      </WorkbenchModeProvider>,
    );

    await waitFor(() => {
      expect(screen.getByTestId('strict-burner-id').textContent).toBe('/dev/sr0');
      expect(inspectSpy).toHaveBeenCalledTimes(1);
    });
    expect(profileCalls).toHaveLength(1);

    fireEvent.click(screen.getByRole('button', { name: /Open Image/i }));
    const pathEl = document.getElementById('hdd-image-path-input');
    expect(pathEl).toHaveProperty('value', 'firmware_and_images/custom_eh55_hdd.bin');

    const toasterSpy = vi.spyOn(sonner, 'Toaster');
    act(() => {
      store.dispatch(setTheme('daylight-bench'));
    });
    unmount();

    render(
      <WorkbenchModeProvider>
        <ToastProvider>
          <StrictVaultProbeHarness />
        </ToastProvider>
      </WorkbenchModeProvider>,
    );
    await waitFor(() => {
      expect(screen.getByTestId('strict-burner-id').textContent).toBe('/dev/sr0');
    });
    const lastToasterProps = toasterSpy.mock.calls.at(-1)?.[0] as
      | { theme?: string; toastOptions?: { className?: string } }
      | undefined;
    expect(lastToasterProps?.theme).toBe('light');
    expect(lastToasterProps?.toastOptions?.className).toContain('bg-white');
    expect(lastToasterProps?.toastOptions?.className).toContain('text-slate-900');
    expect(lastToasterProps?.toastOptions?.className).not.toContain('bg-slate-950');
  });

  it('renders PT-BR ExpressHeader, U99 status, and VaultPreWriteGateCard placeholders without raw booleans or double arrows', async () => {
    setGlobalLocale('pt-BR');
    vi.spyOn(pipelineService, 'inspectSafeTargetDisks').mockResolvedValue([]);
    const origPreWriteGate = vaultService.runPreWriteEmuGate;
    vi.spyOn(vaultService, 'runPreWriteEmuGate')
      .mockImplementationOnce((req) => origPreWriteGate(req))
      .mockImplementationOnce(async (req) => ({
        ...(await origPreWriteGate(req)),
        passed: false,
        iplUntouched: false,
        lethalMmioBlocked: false,
      }));
    renderExpressWithSpy();

    const engBtn = await screen.findByTestId('express-to-engineering-btn');
    expect(engBtn.textContent).toContain('Modo Engenharia');
    expect(engBtn.textContent).not.toContain('→');

    fireEvent.mouseDown(screen.getByTestId('express-tab-u99'));
    fireEvent.click(screen.getByTestId('express-tab-u99'));
    const u99Trigger = await screen.findByTestId('express-u99-run-btn');
    expect(u99Trigger.getAttribute('disabled')).not.toBeNull();
    fireEvent.change(screen.getByLabelText(/Porta Serial/i), { target: { value: 'COM10' } });
    fireEvent.click(u99Trigger);
    const ackBox = await screen.findByTestId('pico-safety-sheet-checkbox');
    fireEvent.click(ackBox);
    fireEvent.click(screen.getByTestId('pico-safety-sheet-confirm-btn'));
    const u99Success = await screen.findByTestId('express-u99-success');
    expect(u99Success.textContent).toContain('Aprovado');
    expect(u99Success.textContent).not.toMatch(/\bPASS\b/);

    fireEvent.mouseDown(screen.getByTestId('express-tab-vault'));
    fireEvent.click(screen.getByTestId('express-tab-vault'));
    const hddInput = await screen.findByTestId('express-vault-hdd-input');
    expect(hddInput).toHaveProperty('placeholder', '\\\\.\\PhysicalDrive2');

    const gateBtn = screen.getByTestId('express-vault-run-gate-btn');
    fireEvent.click(gateBtn);
    await waitFor(() => {
      const vaultText = screen.getByTestId('express-mission-vault').textContent ?? '';
      expect(vaultText).toContain('Proteção Inicial: Sim | Trava de Segurança: Sim');
      expect(vaultText).not.toMatch(/\b(true|false)\b/);
    });

    fireEvent.change(hddInput, { target: { value: '\\\\.\\PhysicalDrive2' } });
    fireEvent.change(screen.getByTestId('express-vault-hdd-confirm-input'), {
      target: { value: 'CONFIRM-PhysicalDrive2' },
    });
    fireEvent.click(screen.getByTestId('express-vault-write-btn'));
    const writeSuccess = await screen.findByTestId('express-vault-write-success');
    expect(writeSuccess.textContent).toContain('Leitura verificada=Sim');
    expect(writeSuccess.textContent).not.toMatch(/\b(true|false)\b/);

    fireEvent.click(gateBtn);
    await waitFor(() => {
      const vaultText = screen.getByTestId('express-mission-vault').textContent ?? '';
      expect(vaultText).toContain('Proteção Inicial: Não | Trava de Segurança: Não');
      expect(vaultText).not.toMatch(/\b(true|false)\b/);
    });
  });
});
