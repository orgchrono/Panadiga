import React from 'react';
import { Compass } from 'lucide-react';
import { useTranslation } from '@/i18n/useTranslation';
import type { HexBookmark } from '@/models';

export interface HexBookmarksPaneProps {
  readonly bookmarks: readonly HexBookmark[];
  readonly selectedBookmark: HexBookmark | null;
  readonly onSelectBookmark: (bm: HexBookmark) => void;
}

export const HexBookmarksPane: React.FC<HexBookmarksPaneProps> = ({
  bookmarks,
  selectedBookmark,
  onSelectBookmark,
}) => {
  const { t } = useTranslation();

  return (
    <div className="flex flex-col h-[520px] lg:h-[680px]">
      <div className="rounded-xl bg-bench-900 border border-slate-800 p-5 shadow-xl space-y-3 flex flex-col h-full">
        <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-300 flex items-center gap-2 shrink-0">
          <Compass className="w-4 h-4 text-cyan-400" />
          <span>{t('hex.criticalBookmarks')}</span>
        </h3>

        <div className="space-y-2 flex-1 min-h-0 overflow-y-auto pr-1 scrollbar-thin scrollbar-thumb-slate-800">
          {bookmarks.length === 0 ? (
            <div className="p-6 text-center text-xs text-slate-500 font-mono">
              {t('hex.noBookmarks')}
            </div>
          ) : (
            bookmarks.map(bm => {
              const isSelected = selectedBookmark?.id === bm.id;
              return (
                <button
                  key={bm.id}
                  type="button"
                  onClick={() => onSelectBookmark(bm)}
                  className={`w-full text-left p-3 rounded-xl border cursor-pointer transition-all ${
                    isSelected
                      ? 'bg-cyan-500/10 border-cyan-500/50 shadow-md shadow-cyan-950/20'
                      : 'bg-slate-950 border-slate-800 hover:border-slate-700'
                  }`}
                >
                  <div className="flex items-center justify-between mb-1">
                    <span className={`text-xs font-bold ${isSelected ? 'text-cyan-400' : 'text-slate-200'}`}>
                      {bm.label}
                    </span>
                    <span className="text-[10px] text-slate-500 font-mono">{bm.offset_hex}</span>
                  </div>
                  <p className="text-[11px] text-slate-400 font-sans">{bm.description}</p>
                </button>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
};
