import React from 'react';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { EmptyState } from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';
import type { HexDumpRow } from '@/models';

export interface HexByteGridPaneProps {
  readonly hexRows: readonly HexDumpRow[];
  readonly loading: boolean;
  readonly onPrevPage: () => void;
  readonly onNextPage: () => void;
}

export const HexByteGridPane: React.FC<HexByteGridPaneProps> = ({
  hexRows,
  loading,
  onPrevPage,
  onNextPage,
}) => {
  const { t } = useTranslation();

  return (
    <div className="flex flex-col h-[520px] lg:h-[680px]">
      <div className="rounded-xl bg-bench-900 border border-slate-800 shadow-xl overflow-hidden flex flex-col h-full">
        <div className="px-4 py-2.5 bg-bench-950 border-b border-slate-800 flex items-center justify-between text-xs text-slate-400 shrink-0">
          <div className="flex items-center gap-6">
            <span className="w-24 font-bold text-slate-500">{t('hex.headerOffset')}</span>
            <span className="w-52 font-bold tracking-wider text-slate-400">
              00 01 02 03 04 05 06 07  08 09 0A 0B 0C 0D 0E 0F
            </span>
            <span className="font-bold text-slate-500">{t('hex.headerAsciiDump')}</span>
          </div>

          <div className="flex items-center gap-1">
            <button
              type="button"
              onClick={onPrevPage}
              className="p-1 rounded-lg hover:bg-slate-800 text-slate-400 hover:text-slate-200 transition-colors focus:outline-none focus:ring-2 focus:ring-slate-400"
              title={t('hex.prevPageTitle')}
              aria-label={t('hex.prevPageTitle')}
            >
              <ChevronLeft className="w-4 h-4" />
            </button>
            <button
              type="button"
              onClick={onNextPage}
              className="p-1 rounded-lg hover:bg-slate-800 text-slate-400 hover:text-slate-200 transition-colors focus:outline-none focus:ring-2 focus:ring-slate-400"
              title={t('hex.nextPageTitle')}
              aria-label={t('hex.nextPageTitle')}
            >
              <ChevronRight className="w-4 h-4" />
            </button>
          </div>
        </div>

        <div className="p-4 bg-slate-950 overflow-x-auto overflow-y-auto space-y-1 text-xs select-text flex-1 min-h-0">
          {loading ? (
            <div className="py-12 text-center text-slate-500">{t('hex.loadingBytes')}</div>
          ) : hexRows.length === 0 ? (
            <EmptyState compact title={t('hex.loadingBytes')} />
          ) : (
            hexRows.map(row => (
              <div
                key={row.offset}
                className="flex items-center gap-6 hover:bg-slate-900/60 px-2 py-0.5 rounded transition-colors group"
              >
                <span className="w-24 text-cyan-400 font-bold shrink-0">{row.offset_hex}</span>
                <div className="w-52 flex items-center gap-3 shrink-0">
                  <span className="text-slate-200 tracking-wider">{row.hex_part1}</span>
                  <span className="text-slate-300 tracking-wider">{row.hex_part2}</span>
                </div>
                <span className="text-emerald-400 tracking-wider shrink-0 font-bold border-l border-slate-800 pl-4 group-hover:text-emerald-300">
                  |{row.ascii}|
                </span>
              </div>
            ))
          )}
        </div>

        <div className="px-4 py-2 bg-bench-950 border-t border-slate-800 flex items-center justify-between text-[11px] text-slate-500">
          <span>{t('hex.footerMode')}</span>
          <div className="flex items-center gap-3">
            <button
              type="button"
              onClick={onPrevPage}
              className="text-slate-400 hover:text-slate-200 underline"
            >
              {t('hex.footerPrev')}
            </button>
            <span>•</span>
            <button
              type="button"
              onClick={onNextPage}
              className="text-slate-400 hover:text-slate-200 underline"
            >
              {t('hex.footerNext')}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
