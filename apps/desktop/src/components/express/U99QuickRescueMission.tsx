import React from 'react';
import { CheckCircle2, Loader2, Radio, ShieldCheck } from 'lucide-react';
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
} from '@/components/ui';
import { AM34_NVRAM_UNCACHED_BASE_HEX } from '@/constants';
import { useTranslation } from '@/i18n/useTranslation';
import type { NvramCleanProgressEvent, PicoPanamon1CleanNvramResponse } from '@/models';
import { ExpressPicoPortField } from './ExpressPicoPortField';
import { formatU99StageLabel } from './expressStageLabels';
import { TechnicalDetailsDrawer, type TechnicalDetailRow } from './TechnicalDetailsDrawer';

const PCT_FULL = 100;

export interface U99QuickRescueMissionProps {
  readonly picoPorts: readonly string[];
  readonly picoPortsLoading: boolean;
  readonly picoPortInput: string;
  readonly onChangePortInput: (port: string) => void;
  readonly onRefreshPorts: () => void;
  readonly u99Cleaning: boolean;
  readonly u99Progress: NvramCleanProgressEvent | null;
  readonly u99Error: string | null;
  readonly u99Report: PicoPanamon1CleanNvramResponse | null;
  readonly onExecuteRescue: () => void;
  readonly onOpenEngineering: () => void;
}

export const U99QuickRescueMission: React.FC<U99QuickRescueMissionProps> = ({
  picoPorts,
  picoPortsLoading,
  picoPortInput,
  onChangePortInput,
  onRefreshPorts,
  u99Cleaning,
  u99Progress,
  u99Error,
  u99Report,
  onExecuteRescue,
  onOpenEngineering,
}) => {
  const { t } = useTranslation();

  const progressPct =
    u99Progress && u99Progress.total > 0
      ? Math.min(PCT_FULL, Math.round((u99Progress.current / u99Progress.total) * PCT_FULL))
      : 0;

  const techRows: readonly TechnicalDetailRow[] = u99Report
    ? [
        { label: t('express.technical.backupLabel'), value: u99Report.backupPath },
        {
          label: `${t('express.technical.sha256Label')} (${t('express.technical.beforeSuffix')})`,
          value: u99Report.sha256Before,
        },
        {
          label: `${t('express.technical.sha256Label')} (${t('express.technical.afterFfSuffix')})`,
          value: u99Report.sha256After,
        },
        {
          label: t('express.technical.geometryLabel'),
          value: t('express.technical.nvramGeometryValue', {
            addr: AM34_NVRAM_UNCACHED_BASE_HEX,
            bytes: u99Report.bytesErased,
          }),
        },
      ]
    : [];

  return (
    <Card data-testid="express-mission-u99" className="border-slate-800 bg-bench-900/90 shadow-xl">
      <CardHeader>
        <div className="flex flex-wrap items-start justify-between gap-2">
          <div>
            <CardTitle className="flex items-center gap-2 text-base text-slate-100">
              <Radio className="w-5 h-5 text-cyan-400" />
              <span>{t('express.u99Mission.title')}</span>
            </CardTitle>
            <CardDescription className="mt-1">{t('express.u99Mission.desc')}</CardDescription>
          </div>
          <Badge variant="secondary" className="font-mono text-[10px]">
            {t('express.u99Mission.badgeSafe')}
          </Badge>
        </div>
      </CardHeader>

      <CardContent className="space-y-5">
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
          {/* Step 1: COM Port */}
          <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-4">
            <ExpressPicoPortField
              picoPorts={picoPorts}
              picoPortsLoading={picoPortsLoading}
              picoPortInput={picoPortInput}
              onChangePortInput={onChangePortInput}
              onRefreshPorts={onRefreshPorts}
              inputId="express-u99-port"
              inputTestId="express-u99-port-input"
              headerTitle={t('express.u99Mission.step1Title')}
            />
          </div>

          {/* Step 2: Safety & Auto Backup */}
          <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-4 space-y-2.5">
            <h3 className="text-xs font-mono font-bold text-cyan-300">
              {t('express.u99Mission.step2Title')}
            </h3>
            <p className="text-xs text-slate-300 leading-relaxed font-sans">
              {t('express.u99Mission.backupSummary')}
            </p>
            <p className="text-[11px] text-amber-300/90 font-sans">
              {t('express.header.safetyGateNote')}
            </p>
          </div>

          {/* Step 3: Run */}
          <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-4 flex flex-col justify-between gap-3">
            <div className="space-y-2">
              <h3 className="text-xs font-mono font-bold text-cyan-300">
                {t('express.u99Mission.step3Title')}
              </h3>
              {u99Progress && (
                <div className="space-y-1">
                  <div className="flex justify-between text-[11px] font-mono text-cyan-300">
                    <span className="truncate">{formatU99StageLabel(u99Progress.stage || u99Progress.detail, t)}</span>
                    <span>{progressPct}%</span>
                  </div>
                  <progress value={progressPct} max={PCT_FULL} className="w-full h-2 rounded-full bg-slate-900 accent-cyan-400" />
                </div>
              )}
              {u99Error && (
                <Alert variant="destructive" className="py-2">
                  <AlertDescription className="text-xs font-mono">{u99Error}</AlertDescription>
                </Alert>
              )}
            </div>

            <Button
              type="button"
              variant="emerald"
              data-testid="express-u99-run-btn"
              disabled={u99Cleaning || !picoPortInput.trim()}
              onClick={onExecuteRescue}
              className="w-full gap-2"
            >
              {u99Cleaning ? (
                <Loader2 className="w-4 h-4 animate-spin" />
              ) : (
                <ShieldCheck className="w-4 h-4" />
              )}
              <span>
                {u99Cleaning ? t('express.u99Mission.runningBtn') : t('express.u99Mission.runBtn')}
              </span>
            </Button>
          </div>
        </div>

        {u99Report && (
          <Alert variant="success" data-testid="express-u99-success">
            <CheckCircle2 className="h-4 w-4 text-emerald-400" />
            <AlertTitle>{t('express.u99Mission.successTitle')}</AlertTitle>
            <AlertDescription className="space-y-1 text-xs">
              <div>
                {t('express.u99Mission.erasedSectorsLabel', {
                  count: u99Report.erasedSectors,
                  bytes: u99Report.bytesErased,
                })}{' '}
                •{' '}
                {t('express.u99Mission.verifiedFfLabel', {
                  status: u99Report.verifiedAllFf ? t('express.common.pass') : t('express.common.fail'),
                })}
              </div>
              <div className="text-slate-200">{t('express.u99Mission.nextStepSummary')}</div>
            </AlertDescription>
          </Alert>
        )}

        <TechnicalDetailsDrawer
          rows={techRows}
          onOpenEngineering={onOpenEngineering}
          testIdPrefix="express-u99-tech"
        />
      </CardContent>
    </Card>
  );
};
