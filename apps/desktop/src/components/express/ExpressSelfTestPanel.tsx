import React from 'react';
import { AlertTriangle, CheckCircle2, Info, Loader2, Play, ShieldCheck, XCircle } from 'lucide-react';
import {
  Alert,
  AlertDescription,
  AlertTitle,
  Badge,
  Button,
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
  EmptyState,
} from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';
import type {
  ExpressSelfTestReport,
  SelfTestCheckId,
  SelfTestCheckStatus,
} from '@/models';

const CHECK_TITLE_KEYS: Readonly<
  Record<
    SelfTestCheckId,
    | 'express.selfTest.profilesTitle'
    | 'express.selfTest.emulatorTitle'
    | 'express.selfTest.mediaTitle'
    | 'express.selfTest.probeTitle'
  >
> = {
  profiles: 'express.selfTest.profilesTitle',
  emulator: 'express.selfTest.emulatorTitle',
  media: 'express.selfTest.mediaTitle',
  probe: 'express.selfTest.probeTitle',
};

function renderStatusIcon(status: SelfTestCheckStatus) {
  if (status === 'pass') return <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />;
  if (status === 'warn') return <AlertTriangle className="w-4 h-4 text-amber-400 shrink-0" />;
  if (status === 'fail') return <XCircle className="w-4 h-4 text-rose-400 shrink-0" />;
  return <Info className="w-4 h-4 text-cyan-400 shrink-0" />;
}

export interface ExpressSelfTestPanelProps {
  readonly running: boolean;
  readonly report: ExpressSelfTestReport | null;
  readonly error: string | null;
  readonly onRunSelfTest: () => void;
}

export const ExpressSelfTestPanel: React.FC<ExpressSelfTestPanelProps> = ({
  running,
  report,
  error,
  onRunSelfTest,
}) => {
  const { t } = useTranslation();

  const overallBadgeVariant = !report
    ? 'secondary'
    : report.standbyDetected || report.overallStatus === 'warn'
      ? 'warning'
      : report.overallStatus === 'fail'
        ? 'destructive'
        : 'success';

  const overallLabel = !report
    ? t('express.selfTest.badgeSafe')
    : report.standbyDetected
      ? t('express.selfTest.overallStandby')
      : report.overallStatus === 'pass'
        ? t('express.selfTest.overallPass')
        : t('express.selfTest.overallAttention');

  const techMetrics = report ? report.checks.filter(check => Boolean(check.technicalMetric)) : [];

  return (
    <Card
      data-testid="express-selftest-panel"
      className="border-slate-800 bg-bench-900/85 shadow-lg"
    >
      <CardHeader className="pb-3">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div>
            <CardTitle className="flex items-center gap-2 text-sm font-mono text-slate-100">
              <ShieldCheck className="w-4 h-4 text-emerald-400" />
              <span>{t('express.selfTest.title')}</span>
            </CardTitle>
            <CardDescription className="text-xs mt-1">
              {t('express.selfTest.subtitle')}
            </CardDescription>
          </div>
          <div className="flex items-center gap-2 shrink-0">
            <Badge
              variant={overallBadgeVariant}
              data-testid="express-selftest-overall-badge"
              className="text-[10px] font-mono"
            >
              {overallLabel}
            </Badge>
            <Button
              type="button"
              variant="emerald"
              size="sm"
              data-testid="express-selftest-run-btn"
              disabled={running}
              onClick={onRunSelfTest}
              className="gap-1.5 font-mono text-xs"
            >
              {running ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Play className="w-3.5 h-3.5" />}
              <span>
                {running ? t('express.selfTest.runningBtn') : t('express.selfTest.runBtn')}
              </span>
            </Button>
          </div>
        </div>
      </CardHeader>

      <CardContent className="space-y-3">
        {error && (
          <Alert variant="destructive" className="py-2">
            <AlertTitle className="text-xs">{t('express.selfTest.errorTitle')}</AlertTitle>
            <AlertDescription className="text-xs font-mono">{error}</AlertDescription>
          </Alert>
        )}

        {report?.standbyDetected && (
          <Alert variant="warning" data-testid="express-selftest-standby-alert" className="py-2.5">
            <AlertTriangle className="w-4 h-4 text-amber-400" />
            <AlertTitle className="text-xs font-mono">
              {t('express.selfTest.standbyAlertTitle')}
            </AlertTitle>
            <AlertDescription className="text-xs">
              {t('express.selfTest.standbyAlertDesc')}
            </AlertDescription>
          </Alert>
        )}

        {!report ? (
          <EmptyState compact title={t('express.selfTest.emptyHint')} />
        ) : (
          <>
            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-2.5">
              {report.checks.map(check => (
                <div
                  key={check.id}
                  data-testid={`express-selftest-item-${check.id}`}
                  className="rounded-xl border border-slate-800 bg-slate-950/75 p-3 space-y-1.5 text-xs"
                >
                  <div className="flex items-center gap-1.5 font-mono font-bold text-slate-100">
                    {renderStatusIcon(check.status)}
                    <span>{t(CHECK_TITLE_KEYS[check.id])}</span>
                  </div>
                  <p className="text-[11px] text-slate-300 leading-snug">{check.detail}</p>
                </div>
              ))}
            </div>
            {techMetrics.length > 0 && (
              <details
                data-testid="express-selftest-tech-details"
                className="rounded-xl border border-slate-800/80 bg-slate-950/50 px-3 py-2 text-[11px]"
              >
                <summary className="cursor-pointer font-mono text-slate-400 hover:text-slate-200 select-none">
                  {t('express.selfTest.techSummaryToggle')}
                </summary>
                <div className="mt-2 grid grid-cols-1 sm:grid-cols-2 gap-1.5 font-mono text-[10px] text-slate-400">
                  {techMetrics.map(check => (
                    <div key={`metric-${check.id}`} className="break-all">
                      {t(CHECK_TITLE_KEYS[check.id])}: {check.technicalMetric}
                    </div>
                  ))}
                </div>
              </details>
            )}
          </>
        )}
      </CardContent>
    </Card>
  );
};
