import React from 'react';
import { Flame, HardDrive, ShieldCheck } from 'lucide-react';
import { EmptyState } from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';
import type { PhysicalDriveInfo } from '@/models';
import { HddSuperblockPresetBar } from './HddSuperblockPresetBar';

const RAW_IMAGE_PRESETS: ReadonlyArray<{ readonly label: string; readonly path: string }> = [
  {
    label: '250GB + TBC (.img)',
    path: 'firmware_and_images/panasonic_dmr_eh55_hdd_250gb_patched.img',
  },
  {
    label: '250GB ODD Stock (.img)',
    path: 'firmware_and_images/panasonic_dmr_eh55_hdd_250gb_odd_stock.img',
  },
  {
    label: 'Original hdd_100.bin',
    path: 'firmware_and_images/panasonic DMR EH-55 Firmware hdd_100.bin',
  },
];

export interface HddWriteConfirmationPanelProps {
  readonly selectedDrive: PhysicalDriveInfo;
  readonly confirmInput: string;
  readonly setConfirmInput: (val: string) => void;
  readonly customSizeGb: number | null;
  readonly setCustomSizeGb: (gb: number | null) => void;
  readonly rawImagePath: string;
  readonly setRawImagePath: (path: string) => void;
  readonly resolvedTargetSectors: number;
  readonly executing: boolean;
  readonly expectedToken: string;
  readonly isTokenValid: boolean;
  readonly handleProceduralFormat: () => Promise<void>;
  readonly handleWriteRawImage: () => Promise<void>;
  readonly handleRestoreMirrors: () => Promise<void>;
}

export const HddWriteConfirmationPanel: React.FC<HddWriteConfirmationPanelProps> = ({
  selectedDrive,
  confirmInput,
  setConfirmInput,
  customSizeGb,
  setCustomSizeGb,
  rawImagePath,
  setRawImagePath,
  resolvedTargetSectors,
  executing,
  expectedToken,
  isTokenValid,
  handleProceduralFormat,
  handleWriteRawImage,
  handleRestoreMirrors,
}) => {
  const { t } = useTranslation();

  return (
    <div className="p-5 rounded-xl bg-slate-950 border border-slate-800 space-y-4">
      <div className="flex items-center gap-2 text-cyan-300 font-semibold text-xs">
        <ShieldCheck className="w-4 h-4 text-cyan-400" />
        <span>
          {t('hdd.writer.confirmSectionTitle', { path: selectedDrive.device_path })}
        </span>
      </div>

      <HddSuperblockPresetBar
        customSizeGb={customSizeGb}
        onChangeCustomSizeGb={setCustomSizeGb}
        resolvedTargetSectors={resolvedTargetSectors}
      />

      <div className="space-y-2">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <label htmlFor="hdd-writer-raw-path" className="text-[11px] text-slate-400">
            {t('hdd.writer.rawImageLabel')}
          </label>
          <div className="flex flex-wrap gap-1.5">
            {RAW_IMAGE_PRESETS.length === 0 ? (
              <EmptyState compact title={t('hdd.writer.rawImageLabel')} />
            ) : (
              RAW_IMAGE_PRESETS.map((preset) => (
                <button
                  key={preset.path}
                  type="button"
                  onClick={() => setRawImagePath(preset.path)}
                  className={`px-2 py-0.5 rounded text-[10px] border transition-colors ${
                    rawImagePath === preset.path
                      ? 'bg-cyan-500/20 text-cyan-200 border-cyan-500/50 font-bold'
                      : 'bg-bench-900 text-slate-400 border-slate-800 hover:border-slate-700'
                  }`}
                >
                  {preset.label}
                </button>
              ))
            )}
          </div>
        </div>
        <input
          id="hdd-writer-raw-path"
          type="text"
          value={rawImagePath}
          onChange={(e) => setRawImagePath(e.target.value)}
          placeholder={t('hdd.writer.rawPlaceholder')}
          className="w-full px-3 py-2 rounded-xl bg-slate-900 border border-slate-700 text-xs text-cyan-300 focus:outline-none focus:border-cyan-500 font-mono"
        />
      </div>

      <div className="space-y-1.5">
        <label htmlFor="hdd-writer-confirm-token" className="text-[11px] text-slate-400 block">
          {t('hdd.writer.tokenLabelPrefix')}{' '}
          <code className="text-amber-400 font-bold">{expectedToken}</code>{' '}
          {t('hdd.writer.tokenLabelSuffix')}
        </label>
        <input
          id="hdd-writer-confirm-token"
          type="text"
          value={confirmInput}
          onChange={(e) => setConfirmInput(e.target.value)}
          placeholder={expectedToken}
          className="w-full px-3 py-2 rounded-xl bg-slate-900 border border-slate-700 text-xs text-amber-300 focus:outline-none focus:border-amber-500 font-mono"
        />
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-3 gap-3 pt-2">
        <button
          type="button"
          onClick={() => void handleProceduralFormat()}
          disabled={executing || !isTokenValid}
          className="py-2.5 px-3 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs flex items-center justify-center gap-1.5 transition-all disabled:opacity-40"
        >
          <HardDrive className="w-4 h-4" />
          <span>{t('hdd.writer.formatBtn')}</span>
        </button>

        <button
          type="button"
          onClick={() => void handleWriteRawImage()}
          disabled={executing || !isTokenValid}
          className="py-2.5 px-3 rounded-xl bg-cyan-500 hover:bg-cyan-400 text-slate-950 font-bold text-xs flex items-center justify-center gap-1.5 transition-all disabled:opacity-40"
        >
          <Flame className="w-4 h-4" />
          <span>{t('hdd.writer.writeRawBtn')}</span>
        </button>

        <button
          type="button"
          onClick={() => void handleRestoreMirrors()}
          disabled={executing || !isTokenValid}
          className="py-2.5 px-3 rounded-xl bg-purple-500 hover:bg-purple-400 text-slate-950 font-bold text-xs flex items-center justify-center gap-1.5 transition-all disabled:opacity-40"
        >
          <ShieldCheck className="w-4 h-4" />
          <span>{t('hdd.writer.restoreMirrorBtn')}</span>
        </button>
      </div>
    </div>
  );
};
