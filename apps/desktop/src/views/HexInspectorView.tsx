import React from 'react';
import {
  HEX32_PAD_WIDTH,
  HEX_INSPECTOR_MAX_IMAGE_BYTES,
  HEX_PAGE_BYTES,
  HEX_SPLIT_INITIAL_PCT,
  HEX_SPLIT_MAX_PCT,
  HEX_SPLIT_MIN_PCT,
  LBA_SECTOR_SIZE_BYTES,
  MEIHDFS_BACKUP_MBR_LBA,
  MEIHDFS_JOURNAL_OFFSET_BYTES,
  MEIHDFS_PART1_OFFSET_BYTES,
} from '@/constants';
import { useHexInspectorViewModel } from '@/viewmodels/useHexInspectorViewModel';
import { useSplitterPersistence } from '@/viewmodels/useSplitterPersistence';
import { MetricCard } from '@/components/MetricCard';
import { StatusBadge } from '@/components/StatusBadge';
import { RangeDndScrubber, ResizableSplitPane } from '@/components/ui';
import { HexBookmarksPane } from '@/components/hex/HexBookmarksPane';
import { HexByteGridPane } from '@/components/hex/HexByteGridPane';
import { useTranslation } from '@/i18n/useTranslation';
import { Binary } from 'lucide-react';

export const HexInspectorView: React.FC = () => {
  const { t } = useTranslation();
  const {
    currentOffset,
    currentLba,
    hexRows,
    bookmarks,
    selectedBookmark,
    jumpInput,
    setJumpInput,
    loading,
    filePathInput,
    setFilePathInput,
    applyFilePath,
    feedbackMessage,
    selectBookmark,
    jumpToOffset,
    jumpToInputOffset,
    nextPage,
    prevPage,
  } = useHexInspectorViewModel();
  const hexSplit = useSplitterPersistence('panadiga.split.hex', HEX_SPLIT_INITIAL_PCT);

  return (
    <div className="space-y-6 max-w-7xl mx-auto pb-12 font-mono">
      <div className="flex flex-col gap-4 p-5 rounded-2xl bg-bench-900 border border-slate-800 shadow-xl">
        <div className="flex flex-col md:flex-row items-start md:items-center justify-between gap-4">
          <div className="flex items-center gap-3.5">
            <div className="p-3 rounded-xl bg-cyan-500/10 text-cyan-400 border border-cyan-500/30">
              <Binary className="w-6 h-6" />
            </div>
            <div>
              <div className="flex items-center gap-2">
                <h2 className="text-base font-bold text-slate-100">{t('hex.title')}</h2>
                <StatusBadge variant="info" label={t('hex.badge')} />
              </div>
              <p className="text-xs text-slate-400 mt-0.5">{t('hex.subtitle')}</p>
            </div>
          </div>

          <div className="flex items-center gap-2">
            <input
              type="text"
              placeholder={t('hex.jumpPlaceholder')}
              value={jumpInput}
              onChange={e => setJumpInput(e.target.value)}
              onKeyDown={e => e.key === 'Enter' && jumpToInputOffset()}
              aria-label={t('hex.inputAria')}
              className="px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-cyan-400 focus:outline-none focus:border-cyan-500 w-36 font-bold focus:ring-1 focus:ring-cyan-500"
            />
            <button
              type="button"
              onClick={jumpToInputOffset}
              className="px-3 py-2 rounded-xl bg-slate-800 hover:bg-slate-750 text-slate-200 text-xs font-semibold border border-slate-700 transition-colors focus:outline-none focus:ring-2 focus:ring-slate-400"
            >
              {t('hex.jumpButton')}
            </button>
          </div>
        </div>

        <div className="flex flex-col sm:flex-row sm:items-end gap-2 pt-3 border-t border-slate-800/80">
          <div className="flex-1 space-y-1">
            <label htmlFor="hex-file-path-input" className="text-[11px] text-slate-400 block">
              {t('hex.pathLabel')}
            </label>
            <input
              id="hex-file-path-input"
              data-testid="hex-file-path-input"
              type="text"
              value={filePathInput}
              onChange={e => setFilePathInput(e.target.value)}
              onKeyDown={e => e.key === 'Enter' && applyFilePath()}
              placeholder={t('hex.pathPlaceholder')}
              className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-cyan-300 focus:outline-none focus:border-cyan-500"
            />
          </div>
          <button
            type="button"
            data-testid="hex-load-file-btn"
            onClick={applyFilePath}
            className="px-3 py-2 rounded-xl bg-slate-800 hover:bg-slate-750 text-slate-200 text-xs font-semibold border border-slate-700 transition-colors shrink-0"
          >
            {t('hex.loadFileBtn')}
          </button>
        </div>
      </div>

      {feedbackMessage && (
        <div className="p-3 rounded-xl bg-emerald-950/80 border border-emerald-500/40 text-emerald-300 text-xs font-mono flex items-center justify-between animate-in fade-in duration-200">
          <span>{feedbackMessage}</span>
        </div>
      )}

      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
        <MetricCard
          title={t('hex.metrics.offsetTitle')}
          value={`0x${currentOffset.toString(16).padStart(HEX32_PAD_WIDTH, '0').toUpperCase()}`}
          subtitle={t('hex.metrics.offsetSub', { bytes: currentOffset.toLocaleString() })}
          variant="cyan"
        />
        <MetricCard
          title={t('hex.metrics.lbaTitle')}
          value={`LBA ${currentLba.toLocaleString()}`}
          subtitle={t('hex.metrics.lbaSub')}
          variant="emerald"
        />
        <MetricCard
          title={t('hex.metrics.bookmarkTitle')}
          value={selectedBookmark ? selectedBookmark.category : t('hex.metrics.bookmarkFree')}
          subtitle={selectedBookmark ? selectedBookmark.label : t('hex.metrics.bookmarkManual')}
          variant="amber"
        />
        <MetricCard
          title={t('hex.metrics.windowTitle')}
          value={`${hexRows.length * 16}`}
          unit={t('hex.metrics.windowUnit')}
          subtitle={t('hex.metrics.windowSub', { rows: hexRows.length })}
          variant="slate"
        />
      </div>

      <RangeDndScrubber
        label={t('hex.scrubberLabel')}
        min={0}
        max={HEX_INSPECTOR_MAX_IMAGE_BYTES}
        step={LBA_SECTOR_SIZE_BYTES}
        startValue={currentOffset}
        endValue={Math.min(HEX_INSPECTOR_MAX_IMAGE_BYTES, currentOffset + hexRows.length * 16)}
        formatValue={(val) =>
          `0x${val.toString(16).toUpperCase().padStart(HEX32_PAD_WIDTH, '0')} (LBA ${Math.floor(val / LBA_SECTOR_SIZE_BYTES)})`
        }
        presets={[
          { label: t('hex.presets.mbrLba0'), start: 0, end: HEX_PAGE_BYTES },
          {
            label: t('hex.presets.journal8mb'),
            start: MEIHDFS_JOURNAL_OFFSET_BYTES,
            end: MEIHDFS_JOURNAL_OFFSET_BYTES + HEX_PAGE_BYTES,
          },
          {
            label: t('hex.presets.mirror28mb'),
            start: MEIHDFS_BACKUP_MBR_LBA * LBA_SECTOR_SIZE_BYTES,
            end: MEIHDFS_BACKUP_MBR_LBA * LBA_SECTOR_SIZE_BYTES + HEX_PAGE_BYTES,
          },
          {
            label: t('hex.presets.part1_32mb'),
            start: MEIHDFS_PART1_OFFSET_BYTES,
            end: MEIHDFS_PART1_OFFSET_BYTES + HEX_PAGE_BYTES,
          },
        ]}
        onChangeRange={start => jumpToOffset(start)}
      />

      <ResizableSplitPane
        initialLeftPercent={hexSplit.initialLeftPercent}
        minLeftPercent={HEX_SPLIT_MIN_PCT}
        maxLeftPercent={HEX_SPLIT_MAX_PCT}
        onLeftPercentChange={hexSplit.onLeftPercentChange}
        ariaLabel={t('hex.splitAria')}
        left={
          <HexBookmarksPane
            bookmarks={bookmarks}
            selectedBookmark={selectedBookmark}
            onSelectBookmark={selectBookmark}
          />
        }
        right={
          <HexByteGridPane
            hexRows={hexRows}
            loading={loading}
            onPrevPage={prevPage}
            onNextPage={nextPage}
          />
        }
      />
    </div>
  );
};
