import React from 'react';
import {
  CheckCircle2,
  Cpu,
  HardDrive,
  Loader2,
  Lock,
  ShieldCheck,
} from 'lucide-react';
import {
  Alert,
  AlertDescription,
  AlertTitle,
  Badge,
  Button,
  EmptyState,
  Input,
  Select,
} from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';
import type {
  ComposedHddFlashReport,
  PreWriteGateReport,
  SafeTargetDiskInfo,
} from '@/models';

const SHA_PREVIEW_LEN = 16;

export interface VaultPreWriteGateCardProps {
  readonly emuGateBusy: boolean;
  readonly emuGateReport: PreWriteGateReport | null;
  readonly emuGateError: string | null;
  readonly onExecuteMandatoryEmuGate: () => void;
  readonly hddTargets: readonly SafeTargetDiskInfo[];
  readonly hddDevicePath: string;
  readonly onChangeHddDevicePath: (path: string) => void;
  readonly hddConfirmToken: string;
  readonly onChangeHddConfirmToken: (tok: string) => void;
  readonly hddBusy: boolean;
  readonly hddReport: ComposedHddFlashReport | null;
  readonly hddError: string | null;
  readonly onExecuteComposedHddFlash: () => void;
}

export const VaultPreWriteGateCard: React.FC<VaultPreWriteGateCardProps> = props => {
  const { t } = useTranslation();
  const gatePassed = props.emuGateReport?.passed ?? false;
  const writeLocked =
    !gatePassed || props.hddBusy || !props.hddDevicePath.trim() || !props.hddConfirmToken.trim();
  const safeDisks = props.hddTargets.filter(d => d.safe_to_flash);

  return (
    <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-4 space-y-3">
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <Cpu className="w-4 h-4 text-amber-400" />
          <h3 className="text-xs font-mono font-bold text-amber-300">{t('express.gate.title')}</h3>
        </div>
        <Badge data-testid="express-vault-gate-status" variant={gatePassed ? 'success' : 'warning'} className="text-[10px] font-mono">
          {gatePassed ? t('express.gate.statusPass') : t('express.gate.statusLocked')}
        </Badge>
      </div>
      <p className="text-[11px] text-slate-400">{t('express.gate.desc')}</p>

      <Button
        type="button"
        variant="default"
        data-testid="express-vault-run-gate-btn"
        disabled={props.emuGateBusy}
        onClick={props.onExecuteMandatoryEmuGate}
        className="w-full gap-2"
      >
        {props.emuGateBusy ? <Loader2 className="w-4 h-4 animate-spin" /> : <ShieldCheck className="w-4 h-4" />}
        <span>{t('express.gate.runBtn')}</span>
      </Button>

      {props.emuGateReport && (
        <div
          className={
            props.emuGateReport.passed
              ? 'rounded-lg border border-emerald-500/30 bg-emerald-500/10 p-2.5 text-[11px] font-mono text-emerald-200 space-y-1'
              : 'rounded-lg border border-rose-500/40 bg-rose-500/10 p-2.5 text-[11px] font-mono text-rose-200 space-y-1'
          }
        >
          <div>
            {t('express.gate.summaryLine1', {
              ipl: props.emuGateReport.iplUntouched ? t('express.common.yes') : t('express.common.no'),
              mmio: props.emuGateReport.lethalMmioBlocked ? t('express.common.yes') : t('express.common.no'),
            })}
          </div>
          <div>
            {t('express.gate.summaryLine2', {
              steps: props.emuGateReport.executedSteps,
              sha: props.emuGateReport.artifactSha256.slice(0, SHA_PREVIEW_LEN),
            })}
          </div>
        </div>
      )}
      {props.emuGateError && (
        <Alert variant="destructive" className="py-2">
          <AlertDescription className="text-xs font-mono">{props.emuGateError}</AlertDescription>
        </Alert>
      )}

      <div className="border-t border-slate-800 pt-3 space-y-2">
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
          {safeDisks.length === 0 ? (
            <div className="space-y-1.5">
              <EmptyState compact title={t('express.guidedSetup.noSafeDisks')} />
              <Input
                aria-label={t('express.gate.hddTargetLabel')}
                data-testid="express-vault-hdd-input"
                value={props.hddDevicePath}
                onChange={e => props.onChangeHddDevicePath(e.target.value)}
                placeholder={t('express.gate.hddTargetPlaceholder')}
              />
            </div>
          ) : (
            <Select
              aria-label={t('express.gate.hddTargetLabel')}
              data-testid="express-vault-hdd-select"
              value={props.hddDevicePath}
              onChange={e => props.onChangeHddDevicePath(e.target.value)}
            >
              {safeDisks.map(d => (
                <option key={d.device_path} value={d.device_path}>
                  {d.display_name} ({d.device_path})
                </option>
              ))}
            </Select>
          )}
          <Input
            aria-label={t('express.gate.hddConfirmLabel')}
            data-testid="express-vault-hdd-confirm-input"
            value={props.hddConfirmToken}
            onChange={e => props.onChangeHddConfirmToken(e.target.value)}
            placeholder={t('express.gate.hddConfirmPlaceholder')}
          />
        </div>

        {props.hddError && (
          <Alert variant="destructive" className="py-2">
            <AlertDescription className="text-xs font-mono">{props.hddError}</AlertDescription>
          </Alert>
        )}

        <Button
          type="button"
          variant="emerald"
          data-testid="express-vault-write-btn"
          disabled={writeLocked}
          onClick={props.onExecuteComposedHddFlash}
          className="w-full gap-2"
        >
          {!gatePassed ? <Lock className="w-4 h-4" /> : props.hddBusy ? <Loader2 className="w-4 h-4 animate-spin" /> : <HardDrive className="w-4 h-4" />}
          <span>{t('express.gate.writeBtn')}</span>
        </Button>

        {props.hddReport && (
          <Alert variant="success" data-testid="express-vault-write-success" className="py-2">
            <CheckCircle2 className="h-4 w-4 text-emerald-400" />
            <AlertTitle className="text-xs">{t('express.gate.hddWriteDone')}</AlertTitle>
            <AlertDescription className="text-[11px] font-mono">
              {t('express.gate.writeSummary', {
                readback: props.hddReport.readbackVerified
                  ? t('express.common.yes')
                  : t('express.common.no'),
                bytes: props.hddReport.p1MainBytesWritten,
              })}
            </AlertDescription>
          </Alert>
        )}
      </div>
    </div>
  );
};
