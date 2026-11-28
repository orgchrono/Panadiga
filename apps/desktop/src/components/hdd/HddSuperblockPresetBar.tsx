import React from 'react';
import {
  DECIMAL_GB_BYTES,
  HDD_DEFAULT_CAPACITY_GB,
  HDD_MAX_CAPACITY_GB,
  HDD_MIN_CAPACITY_GB,
  HDD_WRITER_QUICK_GBS,
  LBA_SECTOR_SIZE_BYTES,
  ONE_TERABYTE_GB,
} from '@/constants';
import { useTranslation } from '@/i18n/useTranslation';
import { EmptyState } from '@/components/ui';

export interface HddSuperblockPresetBarProps {
  readonly customSizeGb: number | null;
  readonly onChangeCustomSizeGb: (gb: number | null) => void;
  readonly resolvedTargetSectors: number;
}

export const HddSuperblockPresetBar: React.FC<HddSuperblockPresetBarProps> = ({
  customSizeGb,
  onChangeCustomSizeGb,
  resolvedTargetSectors,
}) => {
  const { t } = useTranslation();
  const quickGbs: readonly number[] = HDD_WRITER_QUICK_GBS;

  return (
    <div className="p-3.5 rounded-xl bg-bench-900 border border-slate-800 space-y-2.5 text-xs">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="text-[11px] text-slate-300 font-semibold uppercase">
          {t('hdd.writer.superblockTitle')}
        </span>
        <span className="text-[11px] text-emerald-300 font-bold">
          {t('hdd.writer.sectorsSummary', {
            sectors: resolvedTargetSectors.toLocaleString(),
            gb: ((resolvedTargetSectors * LBA_SECTOR_SIZE_BYTES) / DECIMAL_GB_BYTES).toFixed(1),
          })}
        </span>
      </div>
      <div className="flex flex-wrap items-center gap-1.5">
        <button
          type="button"
          onClick={() => onChangeCustomSizeGb(null)}
          className={`px-2.5 py-1 rounded-lg text-[11px] font-bold border transition-colors ${
            customSizeGb === null
              ? 'bg-emerald-500 text-slate-950 border-emerald-400'
              : 'bg-slate-950 text-slate-300 border-slate-800 hover:border-slate-700'
          }`}
        >
          {t('hdd.writer.autoPhysicalPreset')}
        </button>
        {quickGbs.length === 0 ? (
          <EmptyState compact title={t('hdd.writer.autoPhysicalPreset')} />
        ) : (
          quickGbs.map((gb) => {
            const label =
              gb >= ONE_TERABYTE_GB
                ? `${gb / ONE_TERABYTE_GB} ${t('hdd.writer.tbUnit')}`
                : `${gb} GB`;
            return (
              <button
                key={gb}
                type="button"
                onClick={() => onChangeCustomSizeGb(gb)}
                className={`px-2.5 py-1 rounded-lg text-[11px] font-bold border transition-colors ${
                  customSizeGb === gb
                    ? 'bg-emerald-500 text-slate-950 border-emerald-400'
                    : 'bg-slate-950 text-slate-300 border-slate-800 hover:border-slate-700'
                }`}
              >
                {label}
              </button>
            );
          })
        )}
        <input
          type="number"
          aria-label={t('hdd.writer.gbCustomPlaceholder')}
          min={HDD_MIN_CAPACITY_GB}
          max={HDD_MAX_CAPACITY_GB}
          placeholder={t('hdd.writer.gbCustomPlaceholder')}
          value={customSizeGb ?? ''}
          onChange={(e) => {
            const val = e.target.value.trim();
            onChangeCustomSizeGb(
              val === ''
                ? null
                : Math.max(
                    HDD_MIN_CAPACITY_GB,
                    Math.min(HDD_MAX_CAPACITY_GB, Number(val) || HDD_DEFAULT_CAPACITY_GB),
                  ),
            );
          }}
          className="w-24 px-2 py-1 rounded-lg bg-slate-950 border border-slate-700 text-[11px] text-cyan-300 focus:outline-none focus:border-cyan-400 ml-auto"
        />
      </div>
    </div>
  );
};
