import React, { useCallback } from 'react';
import { Provider } from 'react-redux';
import { motion, MotionConfig } from 'framer-motion';
import { Loader2 } from 'lucide-react';
import { HEADER_VIEW_Y_OFFSET_PX, VIEW_TRANSITION_DURATION_SEC } from './constants';
import { Sidebar, MobileSidebarDrawer, type ViewKey } from './components/Sidebar';
import { Header } from './components/Header';
import { ActiveViewSwitch } from './views/ActiveViewSwitch';
import { ExpressView } from './views/ExpressView';
import { ErrorBoundary } from './components/ui/error-boundary';
import {
  BottomConsoleDrawer,
  ComplianceDialog,
  DraggableBenchHud,
  GuidedPipelineBar,
  LeftCommandDock,
  RightTelemetryDock,
  WorkbenchStatusBar,
} from './components/ui';
import { ToastProvider } from './context/ToastContext';
import { WorkbenchModeProvider, useWorkbenchMode } from './context/WorkbenchModeContext';
import { useTranslation } from './i18n/useTranslation';
import { store } from './store';
import { useAppDispatch, useAppSelector } from './store/hooks';
import { setCurrentView, setMobileNavOpen } from './store/slices/shellSlice';
import { useHardwareSsot, useShellTelemetryListener } from './viewmodels/useHardwareSsot';
import { useWorkbenchDocksViewModel } from './viewmodels/useWorkbenchDocksViewModel';

const AppShell: React.FC = () => {
  const { t } = useTranslation();
  const dispatch = useAppDispatch();
  const { ssot, isLoading } = useHardwareSsot();
  const hardwareStatus = useShellTelemetryListener();
  const docksVm = useWorkbenchDocksViewModel();
  const {
    mode, setMode, toggleMode, hudOpen, setHudOpen, toggleHud, pipeline, accessibility,
    complianceModalOpen, acceptCompliance, setComplianceModalOpen,
    docks, toggleLeftDock, toggleRightDock, toggleBottomDock, toggleBottomExpanded,
  } = useWorkbenchMode();
  const currentView = useAppSelector((state) => state.shell.currentView);
  const mobileNavOpen = useAppSelector((state) => state.shell.mobileNavOpen);

  const handleSelectView = useCallback((view: ViewKey) => dispatch(setCurrentView(view)), [dispatch]);
  const handleMobileNavChange = useCallback((open: boolean) => dispatch(setMobileNavOpen(open)), [dispatch]);
  const handleEnterEngineering = useCallback(
    (targetView?: ViewKey) => {
      if (targetView) {
        dispatch(setCurrentView(targetView));
      }
      setMode('engineering');
    },
    [dispatch, setMode],
  );

  const manualsCountLabel = ssot ? `${ssot.indexed_manuals_count} PDFs` : 'SSOT';
  const viewTitles: Partial<Record<ViewKey, string>> = {
    dashboard: t('shell.viewTitles.dashboard'),
    nvram: t('shell.viewTitles.nvram'),
    hdd: t('shell.viewTitles.hdd'),
    picobench: t('shell.viewTitles.picobench'),
    ssotstudio: t('shell.viewTitles.ssotstudio'),
    siliconexplorer: t('shell.viewTitles.siliconexplorer'),
    frmcrypto: t('shell.viewTitles.frmcrypto'),
    manuals: t('shell.viewTitles.manuals', { count: manualsCountLabel }),
    hexinspector: t('shell.viewTitles.hexinspector'),
    unbrick: t('shell.viewTitles.unbrick'),
    settings: t('shell.viewTitles.settings'),
    ...(import.meta.env.MODE === 'android' || !import.meta.env.PROD
      ? { ircommander: t('shell.viewTitles.ircommander') }
      : {}),
  };

  const activeViewTitle = viewTitles[currentView] ?? '';
  const minVddThreshold = ssot?.thresholds.min_vdd_threshold_volts;
  const openCompliance = useCallback(() => setComplianceModalOpen(true), [setComplianceModalOpen]);
  const sharedHwProps = {
    hardwareConnected: hardwareStatus.connected,
    vddVolts: hardwareStatus.vdd_volts,
    minVddThreshold,
  };
  const sharedDockCtrlProps = {
    docks,
    onToggleLeftDock: toggleLeftDock,
    onToggleBottomDock: toggleBottomDock,
    onToggleRightDock: toggleRightDock,
    onOpenCompliance: openCompliance,
  };
  const sidebarProps = {
    currentView,
    onSelectView: handleSelectView,
    ...sharedHwProps,
    nvramCleaned: pipeline.nvramCleaned,
    indexedManualsCount: ssot?.indexed_manuals_count ?? null,
  };

  if (mode === 'express') {
    return (
      <MotionConfig reducedMotion={accessibility.reducedMotion ? 'always' : 'user'}>
        <ErrorBoundary fallbackTitle={t('express.header.badge')}>
          <ExpressView onEnterEngineering={handleEnterEngineering} />
        </ErrorBoundary>
        <ComplianceDialog open={complianceModalOpen} onOpenChange={setComplianceModalOpen} onAccept={acceptCompliance} />
      </MotionConfig>
    );
  }

  return (
    <MotionConfig reducedMotion={accessibility.reducedMotion ? 'always' : 'user'}>
      <div
        data-testid="engineering-shell"
        className="flex flex-col h-dvh w-screen overflow-hidden bg-bench-950 text-slate-100 font-sans"
      >
        <Header
          currentView={currentView}
          currentViewTitle={activeViewTitle}
          selectedModel={docksVm.selectedModel}
          mode={mode}
          onToggleMode={toggleMode}
          onOpenMobileNav={() => handleMobileNavChange(true)}
          onOpenSettings={() => handleSelectView('settings')}
          {...sharedHwProps}
          {...sharedDockCtrlProps}
        />

        <Sidebar {...sidebarProps} />
        <MobileSidebarDrawer open={mobileNavOpen} onOpenChange={handleMobileNavChange} {...sidebarProps} />

        <div className="flex-1 min-h-0 flex flex-row overflow-hidden relative">
          <LeftCommandDock
            open={docks.leftOpen}
            onClose={toggleLeftDock}
            onRunCommand={docksVm.runQuickCommand}
            onOpenPicoBench={() => docksVm.navigateAndFocusPicoSection('all')}
            onOpenSc0Bridge={() => docksVm.navigateAndFocusPicoSection('bridge')}
            onOpenGdbServer={() => docksVm.navigateAndFocusPicoSection('gdb')}
            runningCommandId={docksVm.runningCommandId}
            hardwareConnected={hardwareStatus.connected}
            breakinMode={docksVm.breakinMode}
            hasSsotCommands={Boolean(ssot?.pico_commands.length)}
          />

          <main className="flex-1 min-w-0 min-h-0 overflow-y-auto overflow-x-hidden p-3 sm:p-6 scrollbar-thin scrollbar-thumb-slate-800">
            <div className="max-w-7xl mx-auto">
              {isLoading && !ssot && (
                <div className="mb-3 flex items-center gap-2 text-xs font-mono text-cyan-400">
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  <span>{t('shell.syncingSsot')}</span>
                </div>
              )}
              <GuidedPipelineBar
                currentView={currentView}
                onNavigate={handleSelectView}
                mode={mode}
                onModeChange={setMode}
                hudOpen={hudOpen}
                onToggleHud={toggleHud}
                pipeline={pipeline}
                hardwareConnected={hardwareStatus.connected}
                vddVolts={hardwareStatus.vdd_volts}
                runningCommandId={docksVm.runningCommandId}
              />
            </div>

            <motion.div
              key={currentView}
              initial={{ opacity: 0, y: HEADER_VIEW_Y_OFFSET_PX }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: VIEW_TRANSITION_DURATION_SEC }}
            >
              <ActiveViewSwitch
                currentView={currentView}
                onNavigate={handleSelectView}
                fallbackTitle={t('shell.boundaryFailure', { title: activeViewTitle })}
              />
            </motion.div>
          </main>

          <RightTelemetryDock
            open={docks.rightOpen}
            onClose={toggleRightDock}
            {...sharedHwProps}
            portName={docksVm.selectedPort}
            modelId={docksVm.selectedModel}
            transportMode={docksVm.transportMode}
            gdbRunning={docksVm.gdbRunning}
            gdbListenAddr={docksVm.gdbListenAddr}
            sc0Running={docksVm.sc0Active}
            latestDiagnostic={docksVm.latestDiagnostic}
          />
        </div>

        <BottomConsoleDrawer
          open={docks.bottomOpen}
          expanded={docks.bottomExpanded}
          onToggleExpand={toggleBottomExpanded}
          onClose={toggleBottomDock}
          logs={docksVm.serialLogs}
          onClearLogs={docksVm.clearQuickLogs}
          commandInput={docksVm.consoleInput}
          onCommandInputChange={docksVm.setConsoleInput}
          onSendCommand={docksVm.submitConsoleInput}
          hardwareConnected={hardwareStatus.connected}
        />

        <WorkbenchStatusBar
          currentStageLabel={activeViewTitle}
          {...sharedHwProps}
          portName={docksVm.selectedPort}
          runningCommandId={docksVm.runningCommandId}
          logCount={docksVm.serialLogs.length}
          {...sharedDockCtrlProps}
        />

        <ComplianceDialog open={complianceModalOpen} onOpenChange={setComplianceModalOpen} onAccept={acceptCompliance} />
        <DraggableBenchHud
          vddVolts={hardwareStatus.vdd_volts}
          hardwareConnected={hardwareStatus.connected}
          hudOpen={hudOpen}
          onCloseHud={() => setHudOpen(false)}
          onNavigate={handleSelectView}
        />
      </div>
    </MotionConfig>
  );
};

export const App: React.FC = () => (
  <Provider store={store}>
    <WorkbenchModeProvider>
      <ToastProvider>
        <AppShell />
      </ToastProvider>
    </WorkbenchModeProvider>
  </Provider>
);

export default App;
