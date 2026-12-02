import React from 'react';
import { Cpu, ShieldCheck, RefreshCw, FileCode, Radio } from 'lucide-react';
import { StatusBadge } from '@/components/StatusBadge';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import {
  FLASH_16MB_BYTES,
  FLASH_2MB_BYTES,
  FLASH_4MB_BYTES,
  HEX32_PAD_WIDTH,
  SPANSION_MICROSECTOR_COUNT,
  SPANSION_NVRAM_END_HEX,
  SPANSION_NVRAM_START_HEX,
} from '@/constants';
import type { TranslationKey } from '@/i18n/translations';
import { useTranslation } from '@/i18n/useTranslation';
import { LiveNvramCaptureEvent, NvramCleanReport } from '@/models';

interface NvramActionsCardProps {
  report: NvramCleanReport | null;
  cleaning: boolean;
  cleanSuccess: boolean;
  liveCapture?: LiveNvramCaptureEvent | null;
  capturingLive?: boolean;
  customInputPath?: string;
  onChangeCustomInputPath?: (path: string) => void;
  onExecuteClean: () => void;
  onCaptureLive?: () => void;
  onClearLiveCapture?: () => void;
  onRefresh: () => void;
}

const CHIP_LABEL_BY_BYTES: ReadonlyArray<readonly [number, TranslationKey]> = [
  [FLASH_2MB_BYTES, 'nvram.actions.chip2mb'],
  [FLASH_4MB_BYTES, 'nvram.actions.chip4mb'],
  [FLASH_16MB_BYTES, 'nvram.actions.chip16mb'],
];

function resolveFlashChipKey(flashBytes: number): TranslationKey {
  return CHIP_LABEL_BY_BYTES.find(([bytes]) => bytes === flashBytes)?.[1] ?? 'nvram.actions.chip8mb';
}

function formatAddressHex(offset: number): string {
  return `0x${offset.toString(16).toUpperCase().padStart(HEX32_PAD_WIDTH, '0')}`;
}

function getCleanButtonBody(
  cleaning: boolean,
  cleanSuccess: boolean,
  t: ReturnType<typeof useTranslation>['t'],
): React.ReactNode {
  if (cleaning) {
    return (
      <>
        <RefreshCw className="w-4 h-4 animate-spin" />
        <span>{t('nvram.actions.cleaningBtn')}</span>
      </>
    );
  }
  if (cleanSuccess) {
    return (
      <>
        <ShieldCheck className="w-4 h-4" />
        <span>{t('nvram.actions.cleanedBadge')}</span>
      </>
    );
  }
  return (
    <>
      <FileCode className="w-4 h-4" />
      <span>{t('nvram.actions.surgicalCleanBtn')}</span>
    </>
  );
}

const NvramCustomPathRow: React.FC<{
  readonly customInputPath: string;
  readonly onChangeCustomInputPath: (next: string) => void;
  readonly onRefresh: () => void;
}> = ({ customInputPath, onChangeCustomInputPath, onRefresh }) => {
  const { t } = useTranslation();
  return (
    <div className="flex flex-col sm:flex-row sm:items-end gap-2 pt-3 border-t border-slate-800/80">
      <div className="flex-1 space-y-1">
        <label htmlFor="nvram-custom-path-input" className="text-[11px] text-slate-400 block">
          {t('nvram.actions.pathLabel')}
        </label>
        <Input
          id="nvram-custom-path-input"
          data-testid="nvram-custom-path-input"
          value={customInputPath}
          onChange={e => onChangeCustomInputPath(e.target.value)}
          onKeyDown={e => e.key === 'Enter' && onRefresh()}
          placeholder={t('nvram.actions.pathPlaceholder')}
          className="text-xs font-mono"
        />
      </div>
      <Button
        type="button"
        variant="outline"
        size="sm"
        data-testid="nvram-analyze-file-btn"
        onClick={onRefresh}
        className="shrink-0 gap-1.5"
      >
        <RefreshCw className="w-3.5 h-3.5" />
        <span>{t('nvram.actions.loadFileBtn')}</span>
      </Button>
    </div>
  );
};

const NvramActionsHeaderInfo: React.FC<{
  readonly flashName: string;
  readonly startHex: string;
  readonly endHex: string;
  readonly microsectorCount: number;
  readonly liveCapture: LiveNvramCaptureEvent | null;
}> = ({ flashName, startHex, endHex, microsectorCount, liveCapture }) => {
  const { t } = useTranslation();
  return (
    <div className="flex items-center gap-3.5">
      <div className="p-3 rounded-xl bg-amber-500/10 text-amber-400 border border-amber-500/30">
        <Cpu className="w-6 h-6" />
      </div>
      <div>
        <div className="flex items-center gap-2 flex-wrap">
          <h2 className="text-base font-bold text-slate-100">{flashName}</h2>
          <StatusBadge variant="info" label={t('nvram.actions.topBootBadge')} />
          <StatusBadge variant="neutral" label={t('nvram.actions.packageBadge')} />
          {liveCapture && (
            <StatusBadge
              variant="success"
              label={t('nvram.actions.livePicoBadge', {
                port: liveCapture.port,
                addr: liveCapture.base_bus_address,
              })}
            />
          )}
        </div>
        <p className="text-xs text-slate-400 mt-1">
          {t('nvram.actions.descPrefix')}{' '}
          <code className="text-cyan-400">{startHex}..{endHex}</code>{' '}
          {t('nvram.actions.descMiddle', { count: microsectorCount })}
          {liveCapture && (
            <span className="text-emerald-400 ml-2">
              {t('nvram.actions.liveCaptureInfo', {
                source: liveCapture.source,
                bytes: liveCapture.captured_bytes,
                time: liveCapture.captured_at,
              })}
            </span>
          )}
        </p>
      </div>
    </div>
  );
};

export const NvramActionsCard: React.FC<NvramActionsCardProps> = ({
  report,
  cleaning,
  cleanSuccess,
  liveCapture = null,
  capturingLive = false,
  customInputPath = '',
  onChangeCustomInputPath,
  onExecuteClean,
  onCaptureLive,
  onClearLiveCapture,
  onRefresh,
}) => {
  const { t } = useTranslation();
  const flashBytes = report?.total_flash_bytes ?? 0;

  const startHex = report ? formatAddressHex(report.nvram_offset_start) : SPANSION_NVRAM_START_HEX;
  const endHex = report ? formatAddressHex(report.nvram_offset_end - 1) : SPANSION_NVRAM_END_HEX;
  const flashName = t(resolveFlashChipKey(flashBytes));

  return (
    <div className="flex flex-col gap-4 p-5 rounded-2xl bg-bench-900 border border-slate-800 shadow-xl">
      <div className="flex flex-col md:flex-row items-start md:items-center justify-between gap-4">
        <NvramActionsHeaderInfo
          flashName={flashName}
          startHex={startHex}
          endHex={endHex}
          microsectorCount={report?.microsectors.length ?? SPANSION_MICROSECTOR_COUNT}
          liveCapture={liveCapture}
        />

        <div className="flex items-center gap-2.5 flex-wrap shrink-0">
          {liveCapture && onClearLiveCapture && (
            <Button
              type="button"
              variant="ghost"
              size="sm"
              data-testid="nvram-back-to-disk-btn"
              onClick={onClearLiveCapture}
              className="text-xs text-slate-400 hover:text-slate-200"
            >
              {t('nvram.actions.backToDisk')}
            </Button>
          )}

          {onCaptureLive && (
            <Button
              type="button"
              variant="outline"
              data-testid="nvram-capture-live-btn"
              onClick={onCaptureLive}
              disabled={capturingLive || cleaning}
              className="gap-2 bg-cyan-500/10 hover:bg-cyan-500/20 text-cyan-300 border-cyan-500/40"
            >
              <Radio className={`w-4 h-4 ${capturingLive ? 'animate-pulse' : ''}`} />
              <span>
                {capturingLive ? t('nvram.actions.capturingPico') : t('nvram.actions.captureLiveBtn')}
              </span>
            </Button>
          )}

          <Button
            type="button"
            variant="ghost"
            size="icon"
            onClick={onRefresh}
            title={t('nvram.actions.reloadTooltip')}
            aria-label={t('nvram.actions.reloadTooltip')}
          >
            <RefreshCw className="w-4 h-4 text-slate-400" />
          </Button>

          <Button
            type="button"
            variant="emerald"
            data-testid="nvram-clean-btn"
            onClick={onExecuteClean}
            disabled={cleaning || cleanSuccess || !report || Boolean(liveCapture)}
            className="gap-2"
          >
            {getCleanButtonBody(cleaning, cleanSuccess, t)}
          </Button>
        </div>
      </div>

      {onChangeCustomInputPath && !liveCapture && (
        <NvramCustomPathRow
          customInputPath={customInputPath}
          onChangeCustomInputPath={onChangeCustomInputPath}
          onRefresh={onRefresh}
        />
      )}
    </div>
  );
};
