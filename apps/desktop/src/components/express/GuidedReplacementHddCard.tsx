import React from 'react';
import { CheckCircle2, HardDrive, Loader2, RefreshCw } from 'lucide-react';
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
  ComposedHddFlashReport,
  HddFlashProgressEvent,
  SafeTargetDiskInfo,
} from '@/models';
import { formatHddStageLabel } from './expressStageLabels';

const PCT_FULL = 100;

export interface GuidedReplacementHddCardProps {
  readonly safeDisks: readonly SafeTargetDiskInfo[];
  readonly disksLoading: boolean;
  readonly selectedDiskPath: string;
  readonly onChangeDiskPath: (next: string) => void;
  readonly confirmToken: string;
  readonly onChangeConfirmToken: (next: string) => void;
  readonly expectedToken: string;
  readonly hddBusy: boolean;
  readonly hddProgress: HddFlashProgressEvent | null;
  readonly hddReport: ComposedHddFlashReport | null;
  readonly hddError: string | null;
  readonly onRefreshDisks: () => void;
  readonly onFlashSafeHdd: () => void;
}

export const GuidedReplacementHddCard: React.FC<GuidedReplacementHddCardProps> = ({
  safeDisks,
  disksLoading,
  selectedDiskPath,
  onChangeDiskPath,
  confirmToken,
  onChangeConfirmToken,
  expectedToken,
  hddBusy,
  hddProgress,
  hddReport,
  hddError,
  onRefreshDisks,
  onFlashSafeHdd,
}) => {
  const { t } = useTranslation();
  const canFlash = Boolean(
    selectedDiskPath.trim() && expectedToken && confirmToken.trim() === expectedToken && !hddBusy,
  );
  const progressPct =
    hddProgress && hddProgress.bytesTotal > 0
      ? Math.min(PCT_FULL, Math.round((hddProgress.bytesDone / hddProgress.bytesTotal) * PCT_FULL))
      : 0;

  return (
    <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-4 space-y-3">
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <HardDrive className="w-4 h-4 text-emerald-400" />
          <h3 className="text-xs font-mono font-bold text-emerald-300">
            {t('express.guidedSetup.hddCardTitle')}
          </h3>
        </div>
        <Button
          type="button"
          size="sm"
          variant="ghost"
          data-testid="express-guided-hdd-refresh-btn"
          disabled={disksLoading}
          onClick={onRefreshDisks}
          className="h-6 px-2 text-[11px] gap-1"
        >
          <RefreshCw className={`w-3 h-3 ${disksLoading ? 'animate-spin' : ''}`} />
          <span>{t('express.guidedSetup.scanDisksBtn')}</span>
        </Button>
      </div>
      <p className="text-[11px] text-slate-400">{t('express.guidedSetup.hddCardDesc')}</p>

      {safeDisks.length === 0 ? (
        <EmptyState compact title={t('express.guidedSetup.noSafeDisks')} />
      ) : (
        <div className="space-y-2.5">
          <div className="space-y-1">
            <label htmlFor="express-guided-hdd-select" className="text-[11px] font-mono text-slate-300 block">
              {t('express.guidedSetup.diskSelectLabel')}
            </label>
            <Select
              id="express-guided-hdd-select"
              aria-label={t('express.guidedSetup.diskSelectLabel')}
              data-testid="express-guided-hdd-select"
              value={selectedDiskPath}
              onChange={e => onChangeDiskPath(e.target.value)}
            >
              {safeDisks.map(disk => (
                <option key={disk.device_path} value={disk.device_path}>
                  {disk.display_name} • {disk.size_gb} GB ({disk.device_path})
                </option>
              ))}
            </Select>
          </div>

          <div className="space-y-1">
            <label htmlFor="express-guided-hdd-confirm" className="text-[11px] font-mono text-amber-300 block">
              {t('express.guidedSetup.confirmTokenLabel', { expected: expectedToken || 'CONFIRM-...' })}
            </label>
            <Input
              id="express-guided-hdd-confirm"
              data-testid="express-guided-hdd-confirm-input"
              value={confirmToken}
              onChange={e => onChangeConfirmToken(e.target.value)}
              placeholder={t('express.guidedSetup.confirmTokenPlaceholder')}
              className="text-xs font-mono"
            />
          </div>
        </div>
      )}

      {hddProgress && (
        <div className="space-y-1">
          <div className="flex justify-between text-[11px] font-mono text-cyan-300">
            <span className="truncate">{formatHddStageLabel(hddProgress.stage || hddProgress.detail, t)}</span>
            <span>{progressPct}%</span>
          </div>
          <progress value={progressPct} max={PCT_FULL} className="w-full h-2 rounded-full bg-slate-900 accent-emerald-400" />
        </div>
      )}

      {hddError && (
        <Alert variant="destructive" className="py-2">
          <AlertDescription className="text-xs font-mono">{hddError}</AlertDescription>
        </Alert>
      )}

      <Button
        type="button"
        variant="emerald"
        data-testid="express-guided-hdd-flash-btn"
        disabled={!canFlash}
        onClick={onFlashSafeHdd}
        className="w-full gap-2"
      >
        {hddBusy ? <Loader2 className="w-4 h-4 animate-spin" /> : <HardDrive className="w-4 h-4" />}
        <span>{hddBusy ? t('express.guidedSetup.flashingHddBtn') : t('express.guidedSetup.flashHddBtn')}</span>
      </Button>

      {hddReport && (
        <Alert variant="success" data-testid="express-guided-hdd-success" className="py-2">
          <CheckCircle2 className="h-4 w-4 text-emerald-400" />
          <AlertTitle className="text-xs">{t('express.guidedSetup.hddSuccessTitle')}</AlertTitle>
          <AlertDescription className="text-[11px] font-mono break-all">
            {t('express.guidedSetup.hddSuccessDesc', {
              bytes: hddReport.p1MainBytesWritten || hddReport.diskBytes,
              lba: hddReport.mirrorMainLba,
              backup: hddReport.backupBinPath,
            })}
          </AlertDescription>
        </Alert>
      )}
    </div>
  );
};
