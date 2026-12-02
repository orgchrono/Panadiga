import React from 'react';
import { Loader2, ShieldCheck } from 'lucide-react';
import { Button, Input } from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';
import type { NorDumpProgressEvent } from '@/models';
import { ExpressModeChoiceGroup } from './ExpressModeChoiceGroup';
import { ExpressPicoPortField } from './ExpressPicoPortField';

const PCT_FULL = 100;

function formatNorStageLabel(
  stage: string,
  t: ReturnType<typeof useTranslation>['t'],
): string {
  const lower = stage.toLowerCase();
  if (lower.includes('complete')) return t('express.norMission.stageCaptureComplete');
  if (lower.includes('prepar') || lower.includes('init') || lower.includes('start')) {
    return t('express.norMission.stagePreparing');
  }
  return t('express.norMission.stageGeneric');
}

export interface NorSourceStepCardProps {
  readonly norSourceMode: 'local' | 'pico';
  readonly onSelectSourceMode: (mode: 'local' | 'pico') => void;
  readonly localNorPath: string;
  readonly onChangeLocalNorPath?: (path: string) => void;
  readonly picoPorts: readonly string[];
  readonly picoPortsLoading: boolean;
  readonly picoPortInput: string;
  readonly onChangePortInput?: (port: string) => void;
  readonly onRefreshPorts?: () => void;
  readonly isInspecting: boolean;
  readonly inspectLabel: string;
  readonly norProgress: NorDumpProgressEvent | null;
  readonly onExecuteInspect: () => void;
}

export const NorSourceStepCard: React.FC<NorSourceStepCardProps> = ({
  norSourceMode,
  onSelectSourceMode,
  localNorPath,
  onChangeLocalNorPath,
  picoPorts,
  picoPortsLoading,
  picoPortInput,
  onChangePortInput,
  onRefreshPorts,
  isInspecting,
  inspectLabel,
  norProgress,
  onExecuteInspect,
}) => {
  const { t } = useTranslation();
  const progressPct =
    norProgress && norProgress.total > 0
      ? Math.min(PCT_FULL, Math.round((norProgress.current / norProgress.total) * PCT_FULL))
      : 0;

  return (
    <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-4 space-y-3">
      <h3 className="text-xs font-mono font-bold text-cyan-300">
        {t('express.norMission.step1Title')}
      </h3>
      <ExpressModeChoiceGroup
        activeValue={norSourceMode}
        onSelect={onSelectSourceMode}
        options={[
          { value: 'local', label: t('express.norMission.sourceLocalBtn'), testId: 'express-nor-source-local' },
          { value: 'pico', label: t('express.norMission.sourcePicoBtn'), testId: 'express-nor-source-pico' },
        ]}
      />
      {norSourceMode === 'local' && onChangeLocalNorPath && (
        <div className="space-y-1">
          <label htmlFor="express-nor-local-path" className="block text-[11px] font-mono text-slate-400">
            {t('express.norMission.localPathLabel')}
          </label>
          <Input
            id="express-nor-local-path"
            data-testid="express-nor-local-path-input"
            value={localNorPath}
            onChange={e => onChangeLocalNorPath(e.target.value)}
            placeholder={t('express.norMission.localPathPlaceholder')}
            className="text-xs font-mono"
          />
        </div>
      )}
      {norSourceMode === 'pico' && onChangePortInput && onRefreshPorts && (
        <ExpressPicoPortField
          picoPorts={picoPorts}
          picoPortsLoading={picoPortsLoading}
          picoPortInput={picoPortInput}
          onChangePortInput={onChangePortInput}
          onRefreshPorts={onRefreshPorts}
          inputId="express-nor-port"
          inputTestId="express-nor-port-input"
          refreshTestId="express-nor-refresh-ports-btn"
        />
      )}
      {norProgress && (
        <div className="space-y-1">
          <div className="flex justify-between text-[11px] font-mono text-cyan-300">
            <span className="truncate">{formatNorStageLabel(norProgress.stage, t)}</span>
            <span>{progressPct}%</span>
          </div>
          <progress value={progressPct} max={PCT_FULL} className="w-full h-2 rounded-full bg-slate-900 accent-cyan-400" />
        </div>
      )}
      <Button
        type="button"
        variant="outline"
        data-testid="express-nor-inspect-btn"
        disabled={isInspecting}
        onClick={onExecuteInspect}
        className="w-full gap-2 border-cyan-500/40 text-cyan-200"
      >
        {isInspecting ? <Loader2 className="w-4 h-4 animate-spin" /> : <ShieldCheck className="w-4 h-4" />}
        <span>{inspectLabel}</span>
      </Button>
    </div>
  );
};
