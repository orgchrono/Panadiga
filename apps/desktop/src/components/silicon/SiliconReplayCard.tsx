import React from 'react';
import { AlertTriangle, History, ShieldAlert } from 'lucide-react';
import {
  Alert,
  AlertDescription,
  AlertTitle,
  Button,
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';
import type { NdbLogReplaySummary } from '@/models';
import {
  AIOF_FS0_VA,
  HEX_BYTE_PAD,
  formatHexBytes,
  formatHexU16,
  formatHexU32,
} from './siliconFormatters';

export interface SiliconReplayCardProps {
  readonly busy: boolean;
  readonly replaySummary: NdbLogReplaySummary | null;
  readonly onReplayVolatilePatchLog: () => void;
  readonly onReplayVideoOsdDiagLog: () => void;
}

export const SiliconReplayCard: React.FC<SiliconReplayCardProps> = ({
  busy,
  replaySummary,
  onReplayVolatilePatchLog,
  onReplayVideoOsdDiagLog,
}) => {
  const { t } = useTranslation();

  return (
    <Card>
      <CardHeader>
        <CardTitle className="flex items-center gap-2">
          <History className="w-4 h-4 text-cyan-400" />
          <span>{t('silicon.replayTitle')}</span>
        </CardTitle>
        <CardDescription>{t('silicon.barriersNote')}</CardDescription>
      </CardHeader>
      <CardContent className="space-y-4">
        <div className="flex flex-wrap gap-2">
          <Button
            type="button"
            size="sm"
            variant="outline"
            data-testid="silicon-replay-volatile-btn"
            disabled={busy}
            onClick={onReplayVolatilePatchLog}
          >
            {t('silicon.replayVolatileBtn')}
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            data-testid="silicon-replay-diag-btn"
            disabled={busy}
            onClick={onReplayVideoOsdDiagLog}
          >
            {t('silicon.replayDiagBtn')}
          </Button>
        </div>

        {replaySummary && (
          <div className="space-y-3 text-xs">
            {replaySummary.main3060np_osd_caveat && (
              <Alert variant="warning">
                <AlertTriangle className="w-4 h-4" />
                <AlertTitle>{t('silicon.caveatTitle')}</AlertTitle>
                <AlertDescription>{replaySummary.main3060np_osd_caveat}</AlertDescription>
              </Alert>
            )}

            {replaySummary.bcu_fault && (
              <Alert variant="destructive">
                <ShieldAlert className="w-4 h-4" />
                <AlertTitle>{t('silicon.bcuFaultTitle')}</AlertTitle>
                <AlertDescription>
                  {t('silicon.bcuFaultDetail', {
                    bcberr: replaySummary.bcu_fault.bcberr_hex,
                    addr: formatHexU32(replaySummary.bcu_fault.fault_address).slice(HEX_BYTE_PAD),
                    tasks: replaySummary.bcu_fault.task_dump_count,
                  })}
                </AlertDescription>
              </Alert>
            )}

            {replaySummary.standby_gate_tripped && (
              <Alert variant="destructive">
                <ShieldAlert className="w-4 h-4" />
                <AlertTitle>{t('silicon.standbyTitle')}</AlertTitle>
                <AlertDescription>
                  {`STANDBY_GATE_STOP: ${replaySummary.standby_gate_reason ?? ''}`}
                </AlertDescription>
              </Alert>
            )}

            <div className="p-3 rounded-lg bg-slate-950 border border-slate-800 space-y-1.5">
              <div className="text-[11px] font-bold text-cyan-300">{t('silicon.ddReadsTitle')}</div>
              {replaySummary.dd_reads.length === 0 ? (
                <div className="text-[11px] text-slate-500">{t('silicon.emptyDdReads')}</div>
              ) : (
                replaySummary.dd_reads.map((dd) => (
                  <div
                    key={`${dd.base_va}-${dd.words.join(',')}`}
                    className="text-[11px] text-slate-300 break-all"
                  >
                    <span className="text-emerald-400 font-bold">{formatHexU32(dd.base_va)}</span>:{' '}
                    {formatHexBytes(dd.bytes)}
                  </div>
                ))
              )}
            </div>

            {replaySummary.write_echoes.length > 0 && (
              <div className="p-3 rounded-lg bg-slate-950 border border-slate-800 space-y-1">
                <div className="text-[11px] font-bold text-amber-300">{t('silicon.echoesTitle')}</div>
                {replaySummary.write_echoes.map((echo) => (
                  <div
                    key={`${echo.addr}-${echo.old_value}-${echo.new_value}`}
                    className="text-[11px] text-slate-300"
                  >
                    {`${formatHexU32(echo.addr)}: ${formatHexU16(echo.old_value)} -> ${formatHexU16(echo.new_value)}${echo.addr === AIOF_FS0_VA ? ' (AIOF_FS0)' : ''}`}
                  </div>
                ))}
              </div>
            )}
          </div>
        )}
      </CardContent>
    </Card>
  );
};
