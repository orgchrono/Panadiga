import React from 'react';
import { Layers, Loader2 } from 'lucide-react';
import {
  MmioFirewallCard,
  StudioMenusAndThemesGrid,
  StudioPowerAndSocGrid,
} from '@/components/studio';
import { Badge } from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';
import { useSsotStudioViewModel } from '@/viewmodels/useSsotStudioViewModel';

export const SsotStudioView: React.FC = () => {
  const { t } = useTranslation();
  const vm = useSsotStudioViewModel();

  return (
    <div className="space-y-6 max-w-6xl mx-auto pb-12 font-mono">
      <div className="rounded-2xl bg-bench-900 border border-slate-800 p-5 shadow-xl flex flex-col lg:flex-row lg:items-center justify-between gap-4">
        <div className="flex items-center gap-3.5">
          <div className="p-3 rounded-xl bg-cyan-500/10 text-cyan-400 border border-cyan-500/30">
            <Layers className="w-6 h-6" />
          </div>
          <div>
            <h2 className="text-base font-bold text-slate-100">{t('studio.title')}</h2>
            <p className="text-xs text-slate-400 font-sans mt-0.5">{t('studio.subtitle')}</p>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-2 text-xs">
          <Badge variant="secondary">
            {t('studio.promptLabel')}: {vm.config.prompt}
          </Badge>
          <Badge variant="default" data-testid="ssotstudio-contract-hash">
            {t('studio.contractHashLabel')}: {vm.contractHashHex}
          </Badge>
        </div>
      </div>

      {vm.isLoading && (
        <div className="flex items-center gap-2 text-xs text-cyan-400">
          <Loader2 className="w-3.5 h-3.5 animate-spin" />
          <span>{t('studio.loadingLabel')}</span>
        </div>
      )}

      <MmioFirewallCard
        mmioInput={vm.mmioInput}
        onChangeMmioInput={vm.setMmioInput}
        contrastValue={vm.contrastValue}
        onChangeContrastValue={vm.updateThemeContrast}
        busy={vm.busy}
        validationError={vm.validationError}
        validationStatus={vm.validationStatus}
        saveMessage={vm.saveMessage}
        onValidateMmioProbe={() => void vm.validateMmioProbe()}
        onSaveConfiguration={() => void vm.saveConfiguration()}
      />

      <StudioMenusAndThemesGrid
        menus={vm.config.menus}
        themes={vm.config.themes}
        selectedMenuId={vm.selectedMenuId}
        onSelectMenuId={vm.setSelectedMenuId}
      />

      <StudioPowerAndSocGrid
        powerProfiles={vm.config.power_profiles}
        socTargets={vm.config.soc_targets}
      />
    </div>
  );
};
