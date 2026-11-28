import React from 'react';
import {
  Activity,
  CheckCircle2,
  RotateCcw,
  ShieldAlert,
  Terminal,
} from 'lucide-react';
import {
  Alert,
  AlertDescription,
  AlertTitle,
  Button,
  Card,
  CardContent,
  CardHeader,
  CardTitle,
  EmptyState,
} from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';
import type {
  NdbDdResult,
  RollbackReport,
  SiliconPatchWidth,
  VolatileDiffReport,
} from '@/models';
import {
  formatHexByte,
  formatHexBytes,
  formatHexU32,
} from './siliconFormatters';

export interface SiliconVolatilePatchCardProps {
  readonly ports: readonly string[];
  readonly selectedPort: string;
  readonly onSelectPort: (port: string) => void;
  readonly targetAddrHex: string;
  readonly onChangeTargetAddrHex: (addr: string) => void;
  readonly patchHex: string;
  readonly onChangePatchHex: (hex: string) => void;
  readonly width: SiliconPatchWidth;
  readonly onChangeWidth: (width: SiliconPatchWidth) => void;
  readonly confirmVolatile: boolean;
  readonly onChangeConfirmVolatile: (checked: boolean) => void;
  readonly busy: boolean;
  readonly liveSnapshot: NdbDdResult | null;
  readonly barrierError: string | null;
  readonly statusMessage: string | null;
  readonly patchReport: VolatileDiffReport | null;
  readonly rollbackReport: RollbackReport | null;
  readonly onReadLiveSnapshot: () => void;
  readonly onApplyVolatilePatch: () => void;
  readonly onRollbackLastPatches: () => void;
}

export const SiliconVolatilePatchCard: React.FC<SiliconVolatilePatchCardProps> = ({
  ports,
  selectedPort,
  onSelectPort,
  targetAddrHex,
  onChangeTargetAddrHex,
  patchHex,
  onChangePatchHex,
  width,
  onChangeWidth,
  confirmVolatile,
  onChangeConfirmVolatile,
  busy,
  liveSnapshot,
  barrierError,
  statusMessage,
  patchReport,
  rollbackReport,
  onReadLiveSnapshot,
  onApplyVolatilePatch,
  onRollbackLastPatches,
}) => {
  const { t } = useTranslation();

  return (
    <Card>
      <CardHeader>
        <CardTitle className="flex items-center gap-2">
          <Terminal className="w-4 h-4 text-amber-400" />
          <span>{t('silicon.patchCardTitle')}</span>
        </CardTitle>
      </CardHeader>
      <CardContent className="space-y-4 text-xs">
        <div className="grid grid-cols-1 md:grid-cols-4 gap-3">
          <div className="space-y-1">
            <label htmlFor="silicon-port-select" className="text-slate-400 block">
              {t('silicon.portLabel')}
            </label>
            {ports.length === 0 ? (
              <EmptyState compact title={t('silicon.portLabel')} />
            ) : (
              <select
                id="silicon-port-select"
                value={selectedPort}
                onChange={(e) => onSelectPort(e.target.value)}
                className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-slate-100"
              >
                {ports.map((p) => (
                  <option key={p} value={p}>{p}</option>
                ))}
              </select>
            )}
          </div>

          <div className="space-y-1">
            <label htmlFor="silicon-target-addr-input" className="text-slate-400 block">
              {t('silicon.addrLabel')}
            </label>
            <input
              id="silicon-target-addr-input"
              data-testid="silicon-target-addr-input"
              type="text"
              value={targetAddrHex}
              onChange={(e) => onChangeTargetAddrHex(e.target.value)}
              className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-slate-100"
            />
          </div>

          <div className="space-y-1">
            <label htmlFor="silicon-patch-hex-input" className="text-slate-400 block">
              {t('silicon.patchLabel')}
            </label>
            <input
              id="silicon-patch-hex-input"
              data-testid="silicon-patch-hex-input"
              type="text"
              value={patchHex}
              onChange={(e) => onChangePatchHex(e.target.value)}
              className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-slate-100"
            />
          </div>

          <div className="space-y-1">
            <label htmlFor="silicon-width-select" className="text-slate-400 block">
              {t('silicon.widthLabel')}
            </label>
            <select
              id="silicon-width-select"
              value={width}
              onChange={(e) => {
                const v = e.target.value;
                onChangeWidth(v === 'bytes' ? 'bytes' : 'u16');
              }}
              className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-slate-100"
            >
              <option value="u16">{t('silicon.widthU16Label')}</option>
              <option value="bytes">{t('silicon.widthBytesLabel')}</option>
            </select>
          </div>
        </div>

        <label className="flex items-center gap-2 text-slate-300 cursor-pointer">
          <input
            type="checkbox"
            data-testid="silicon-volatile-confirm-checkbox"
            checked={confirmVolatile}
            onChange={(e) => onChangeConfirmVolatile(e.target.checked)}
            className="rounded border-slate-600 bg-slate-950"
          />
          <span>{t('silicon.confirmCheckboxLabel')}</span>
        </label>

        <div className="flex flex-wrap gap-2">
          <Button
            type="button"
            size="sm"
            variant="secondary"
            data-testid="silicon-live-dd-btn"
            disabled={busy}
            onClick={onReadLiveSnapshot}
          >
            <Terminal className="w-3.5 h-3.5 mr-1.5" />
            <span>{t('silicon.liveDdBtn')}</span>
          </Button>
          <Button
            type="button"
            size="sm"
            data-testid="silicon-apply-patch-btn"
            disabled={busy}
            onClick={onApplyVolatilePatch}
          >
            <Activity className="w-3.5 h-3.5 mr-1.5" />
            <span>{t('silicon.applyPatchBtn')}</span>
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            data-testid="silicon-rollback-btn"
            disabled={busy}
            onClick={onRollbackLastPatches}
          >
            <RotateCcw className="w-3.5 h-3.5 mr-1.5" />
            <span>{t('silicon.rollbackBtn')}</span>
          </Button>
        </div>

        {liveSnapshot && (
          <div className="p-3 rounded-lg bg-slate-950 border border-cyan-500/40 text-[11px] text-cyan-200 break-all">
            {`${formatHexU32(liveSnapshot.base_va)}: ${formatHexBytes(liveSnapshot.bytes)}`}
          </div>
        )}

        {barrierError && (
          <Alert variant="destructive" data-testid="silicon-barrier-error">
            <ShieldAlert className="w-4 h-4" />
            <AlertTitle>{t('silicon.barrierBlockedTitle')}</AlertTitle>
            <AlertDescription>{barrierError}</AlertDescription>
          </Alert>
        )}

        {statusMessage && (
          <Alert data-testid="silicon-status-banner">
            <CheckCircle2 className="w-4 h-4 text-emerald-400" />
            <AlertTitle>{t('silicon.telemetryTitle')}</AlertTitle>
            <AlertDescription>{statusMessage}</AlertDescription>
          </Alert>
        )}

        {patchReport && patchReport.changes.length > 0 && (
          <div className="p-3 rounded-lg bg-slate-950 border border-slate-800 space-y-1">
            <div className="text-[11px] font-bold text-cyan-300">{t('silicon.diffTitle')}</div>
            {patchReport.before_snapshots.map((snap) => (
              <div
                key={`before-${snap.base_va}-${snap.words.join(',')}`}
                className="text-[11px] text-slate-400 break-all"
              >
                {`${t('silicon.beforeSnapshotLabel')} ${formatHexU32(snap.base_va)}: ${formatHexBytes(snap.bytes)}`}
              </div>
            ))}
            {patchReport.after_snapshots.map((snap) => (
              <div
                key={`after-${snap.base_va}-${snap.words.join(',')}`}
                className="text-[11px] text-cyan-200 break-all"
              >
                {`${t('silicon.afterSnapshotLabel')} ${formatHexU32(snap.base_va)}: ${formatHexBytes(snap.bytes)}`}
              </div>
            ))}
            {patchReport.changes.map((entry) => (
              <div key={entry.addr} className="text-[11px] text-slate-300">
                {`diff ${formatHexU32(entry.addr)}: 0x${formatHexByte(entry.before)} -> 0x${formatHexByte(entry.after)}`}
              </div>
            ))}
          </div>
        )}

        {rollbackReport && (
          <div className="p-3 rounded-lg bg-slate-950 border border-emerald-500/40 text-emerald-300">
            {t('silicon.rollbackSummary', {
              clean: String(rollbackReport.verified_clean),
              ops: rollbackReport.restored_ops,
              bytes: rollbackReport.restored_bytes,
            })}
          </div>
        )}
      </CardContent>
    </Card>
  );
};
