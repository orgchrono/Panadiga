/**
 * @file views/ActiveViewSwitch.tsx
 * @brief Lazy-loaded engineering workbench view router switch.
 */

import React, { Suspense, lazy } from 'react';
import { Loader2 } from 'lucide-react';
import { ErrorBoundary } from '../components/ui/error-boundary';
import { isAndroidCommanderEnabled } from '../config/platform';
import type { ViewKey } from '../components/Sidebar';
import { useTranslation } from '../i18n/useTranslation';

const DashboardView = lazy(() => import('./DashboardView').then((m) => ({ default: m.DashboardView })));
const NvramView = lazy(() => import('./NvramView').then((m) => ({ default: m.NvramView })));
const HddStorageView = lazy(() => import('./HddStorageView').then((m) => ({ default: m.HddStorageView })));
const PicoBenchView = lazy(() => import('./PicoBenchView').then((m) => ({ default: m.PicoBenchView })));
const SsotStudioView = lazy(() => import('./SsotStudioView').then((m) => ({ default: m.SsotStudioView })));
const SiliconExplorerView = lazy(() => import('./SiliconExplorerView').then((m) => ({ default: m.SiliconExplorerView })));
const FrmCryptoView = lazy(() => import('./FrmCryptoView').then((m) => ({ default: m.FrmCryptoView })));
const ManualsView = lazy(() => import('./ManualsView').then((m) => ({ default: m.ManualsView })));
const HexInspectorView = lazy(() => import('./HexInspectorView').then((m) => ({ default: m.HexInspectorView })));
const UnbrickView = lazy(() => import('./UnbrickView').then((m) => ({ default: m.UnbrickView })));
const SettingsView = lazy(() => import('./SettingsView').then((m) => ({ default: m.SettingsView })));
const IrCommanderView =
  import.meta.env.MODE === 'android' || !import.meta.env.PROD
    ? lazy(() => import('./IrCommanderView').then((m) => ({ default: m.IrCommanderView })))
    : null;

export const ViewLoadingFallback: React.FC = () => {
  const { t } = useTranslation();
  return (
    <div className="flex flex-col items-center justify-center min-h-[400px] h-full gap-3 text-slate-400">
      <Loader2 className="w-8 h-8 animate-spin text-cyan-400" />
      <span className="text-sm font-mono tracking-wide animate-pulse">{t('app.loading')}</span>
    </div>
  );
};

export interface ActiveViewSwitchProps {
  readonly currentView: ViewKey;
  readonly onNavigate: (view: ViewKey) => void;
  readonly isLoading?: boolean;
  readonly fallbackTitle: string;
}

export const ActiveViewSwitch: React.FC<ActiveViewSwitchProps> = ({
  currentView,
  onNavigate,
  isLoading = false,
  fallbackTitle,
}) => {
  const renderView = () => {
    if (IrCommanderView && isAndroidCommanderEnabled() && currentView === 'ircommander') {
      return <IrCommanderView />;
    }
    switch (currentView) {
      case 'dashboard': return <DashboardView onNavigate={onNavigate} />;
      case 'nvram': return <NvramView onNavigate={onNavigate} />;
      case 'hdd': return <HddStorageView onNavigate={onNavigate} />;
      case 'picobench': return <PicoBenchView onNavigate={onNavigate} />;
      case 'ssotstudio': return <SsotStudioView />;
      case 'siliconexplorer': return <SiliconExplorerView />;
      case 'frmcrypto': return <FrmCryptoView />;
      case 'manuals': return <ManualsView />;
      case 'hexinspector': return <HexInspectorView />;
      case 'unbrick': return <UnbrickView />;
      case 'settings': return <SettingsView />;
      default: return null;
    }
  };

  if (isLoading) {
    return <ViewLoadingFallback />;
  }

  return (
    <ErrorBoundary fallbackTitle={fallbackTitle}>
      <Suspense fallback={<ViewLoadingFallback />}>{renderView()}</Suspense>
    </ErrorBoundary>
  );
};
