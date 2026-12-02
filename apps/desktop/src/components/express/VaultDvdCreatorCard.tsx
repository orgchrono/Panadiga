import React from 'react';
import { CheckCircle2, Disc3, Loader2, RefreshCw } from 'lucide-react';
import {
  Alert,
  AlertDescription,
  AlertTitle,
  Button,
  EmptyState,
  Input,
  Select,
} from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';
import type {
  DvdBurnProgressEvent,
  DvdCreatorReport,
  OpticalBurnerDriveInfo,
} from '@/models';
import { ExpressModeChoiceGroup } from './ExpressModeChoiceGroup';

const PCT_FULL = 100;

export interface VaultDvdCreatorCardProps {
  readonly opticalBurners: readonly OpticalBurnerDriveInfo[];
  readonly dvdTargetMode: 'iso' | 'burner';
  readonly onSelectDvdTargetMode: (mode: 'iso' | 'burner') => void;
  readonly selectedBurnerId: string;
  readonly onSelectBurnerId: (id: string) => void;
  readonly dvdConfirmToken: string;
  readonly onChangeDvdConfirmToken: (tok: string) => void;
  readonly dvdBusy: boolean;
  readonly dvdProgress: DvdBurnProgressEvent | null;
  readonly dvdReport: DvdCreatorReport | null;
  readonly dvdError: string | null;
  readonly onRefreshBurners: () => void;
  readonly onExecuteDvdCreate: () => void;
}

export const VaultDvdCreatorCard: React.FC<VaultDvdCreatorCardProps> = props => {
  const { t } = useTranslation();
  const pct = props.dvdProgress ? Math.min(PCT_FULL, props.dvdProgress.percent) : 0;

  return (
    <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-4 space-y-3">
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <Disc3 className="w-4 h-4 text-cyan-400" />
          <h3 className="text-xs font-mono font-bold text-cyan-300">{t('express.dvd.title')}</h3>
        </div>
        <Button type="button" size="sm" variant="ghost" onClick={props.onRefreshBurners} className="h-6 px-2 text-[11px] gap-1">
          <RefreshCw className="w-3 h-3" />
          <span>{t('express.dvd.scanBurnersBtn')}</span>
        </Button>
      </div>
      <p className="text-[11px] text-slate-400">{t('express.dvd.desc')}</p>

      <ExpressModeChoiceGroup
        activeValue={props.dvdTargetMode}
        activeVariant="emerald"
        onSelect={props.onSelectDvdTargetMode}
        options={[
          { value: 'iso', label: t('express.dvd.modeIso'), testId: 'express-dvd-mode-iso' },
          { value: 'burner', label: t('express.dvd.modeBurner'), testId: 'express-dvd-mode-burner' },
        ]}
      />

      {props.dvdTargetMode === 'burner' && (
        <div className="space-y-2">
          {props.opticalBurners.length === 0 ? (
            <EmptyState compact title={t('express.dvd.noBurnersFound')} />
          ) : (
            <Select
              aria-label={t('express.dvd.modeBurner')}
              data-testid="express-dvd-burner-select"
              value={props.selectedBurnerId}
              onChange={e => props.onSelectBurnerId(e.target.value)}
            >
              {props.opticalBurners.map(b => (
                <option key={b.deviceId} value={b.deviceId}>
                  {b.displayName} • {b.minWriteSpeedLabel}
                </option>
              ))}
            </Select>
          )}
          <Input
            aria-label={t('express.dvd.confirmLabel')}
            data-testid="express-dvd-confirm-input"
            value={props.dvdConfirmToken}
            onChange={e => props.onChangeDvdConfirmToken(e.target.value)}
            placeholder={t('express.dvd.confirmPlaceholder')}
          />
        </div>
      )}

      {props.dvdProgress && (
        <div className="space-y-1">
          <div className="flex justify-between text-[11px] font-mono text-cyan-300">
            <span className="truncate">{props.dvdProgress.detail}</span>
            <span>{pct}%</span>
          </div>
          <progress value={pct} max={PCT_FULL} className="w-full h-2 rounded-full bg-slate-900 accent-cyan-400" />
        </div>
      )}
      {props.dvdError && (
        <Alert variant="destructive" className="py-2">
          <AlertDescription className="text-xs font-mono">{props.dvdError}</AlertDescription>
        </Alert>
      )}

      <Button
        type="button"
        variant="secondary"
        data-testid="express-dvd-create-btn"
        disabled={props.dvdBusy}
        onClick={props.onExecuteDvdCreate}
        className="w-full gap-2"
      >
        {props.dvdBusy ? <Loader2 className="w-4 h-4 animate-spin" /> : <Disc3 className="w-4 h-4" />}
        <span>{props.dvdTargetMode === 'burner' ? t('express.dvd.burnBtn') : t('express.dvd.createIsoBtn')}</span>
      </Button>

      {props.dvdReport && (
        <Alert variant="success" data-testid="express-dvd-success" className="py-2">
          <CheckCircle2 className="h-4 w-4 text-emerald-400" />
          <AlertTitle className="text-xs">{t('express.dvd.successTitle')}</AlertTitle>
          <AlertDescription className="text-[11px] font-mono break-all">
            {props.dvdReport.volumeLabel} •{' '}
            {props.dvdReport.writeSpeedPolicy === '1x_or_drive_minimum_dao'
              ? t('express.dvd.policy1xLabel')
              : props.dvdReport.writeSpeedPolicy}{' '}
            •{' '}
            {t(
              props.dvdReport.inspection.overall_status === 'PASS'
                ? 'express.dvd.statusPass'
                : 'express.dvd.statusAttention',
            )}
          </AlertDescription>
        </Alert>
      )}
    </div>
  );
};
