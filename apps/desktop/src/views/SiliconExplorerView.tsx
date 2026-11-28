import React from 'react';
import { Cpu, Loader2 } from 'lucide-react';
import { Badge } from '@/components/ui';
import { SiliconReplayCard, SiliconVolatilePatchCard } from '@/components/silicon';
import { useTranslation } from '@/i18n/useTranslation';
import { useSiliconExplorerViewModel } from '@/viewmodels/useSiliconExplorerViewModel';

export const SiliconExplorerView: React.FC = () => {
  const { t } = useTranslation();
  const vm = useSiliconExplorerViewModel();

  return (
    <div className="space-y-6 max-w-6xl mx-auto pb-12 font-mono">
      <div className="rounded-2xl bg-bench-900 border border-slate-800 p-5 shadow-xl flex flex-col lg:flex-row lg:items-center justify-between gap-4">
        <div className="flex items-center gap-3.5">
          <div className="p-3 rounded-xl bg-amber-500/10 text-amber-400 border border-amber-500/30">
            <Cpu className="w-6 h-6" />
          </div>
          <div>
            <h2 className="text-base font-bold text-slate-100">{t('silicon.title')}</h2>
            <p className="text-xs text-slate-400 font-sans mt-0.5">{t('silicon.subtitle')}</p>
          </div>
        </div>
        <Badge variant="warning">{t('silicon.badgeHeader')}</Badge>
      </div>

      {vm.isLoading && (
        <div className="flex items-center gap-2 text-xs text-cyan-400">
          <Loader2 className="w-3.5 h-3.5 animate-spin" />
          <span>{t('silicon.loadingPortsLabel')}</span>
        </div>
      )}

      <SiliconReplayCard
        busy={vm.busy}
        replaySummary={vm.replaySummary}
        onReplayVolatilePatchLog={() => void vm.replayVolatilePatchLog()}
        onReplayVideoOsdDiagLog={() => void vm.replayVideoOsdDiagLog()}
      />

      <SiliconVolatilePatchCard
        ports={vm.ports}
        selectedPort={vm.selectedPort}
        onSelectPort={vm.setSelectedPort}
        targetAddrHex={vm.targetAddrHex}
        onChangeTargetAddrHex={vm.setTargetAddrHex}
        patchHex={vm.patchHex}
        onChangePatchHex={vm.setPatchHex}
        width={vm.width}
        onChangeWidth={vm.setWidth}
        confirmVolatile={vm.confirmVolatile}
        onChangeConfirmVolatile={vm.setConfirmVolatile}
        busy={vm.busy}
        liveSnapshot={vm.liveSnapshot}
        barrierError={vm.barrierError}
        statusMessage={vm.statusMessage}
        patchReport={vm.patchReport}
        rollbackReport={vm.rollbackReport}
        onReadLiveSnapshot={() => void vm.readLiveSnapshot()}
        onApplyVolatilePatch={() => void vm.applyVolatilePatch()}
        onRollbackLastPatches={() => void vm.rollbackLastPatches()}
      />
    </div>
  );
};
