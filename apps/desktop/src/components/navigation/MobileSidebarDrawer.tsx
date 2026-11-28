import React from 'react';
import { Activity, Layers } from 'lucide-react';
import { Dialog, DialogContent, DialogHeader, DialogTitle, EmptyState } from '@/components/ui';
import { PICO_BROWNOUT_FLOOR_VOLTS } from '@/constants';
import { useTranslation } from '@/i18n/useTranslation';
import { isTargetPowered } from '@/utils/formatters';
import { buildNavGroups, getGroupStepOffset, type SidebarProps } from './navGroups';
import { NavTabButton } from './NavTabButton';

export interface MobileSidebarDrawerProps extends SidebarProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

export const MobileSidebarDrawer: React.FC<MobileSidebarDrawerProps> = ({
  open,
  onOpenChange,
  currentView,
  onSelectView,
  vddVolts = 0.0,
  minVddThreshold,
  hardwareConnected = false,
  nvramCleaned = false,
  indexedManualsCount = null,
  flashSizeMb = 8,
}) => {
  const { t } = useTranslation();
  const powered = isTargetPowered(vddVolts, minVddThreshold);
  const navGroups = buildNavGroups(t, vddVolts, powered, nvramCleaned, indexedManualsCount);

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="left-0 top-0 translate-x-0 translate-y-0 h-full w-72 max-w-[85vw] p-0 bg-bench-950 border-r border-slate-800 rounded-none flex flex-col">
        <DialogHeader className="sr-only">
          <DialogTitle>{t('nav.drawerTitle')}</DialogTitle>
        </DialogHeader>
        <div className="flex-1 overflow-y-auto pt-2 flex flex-col justify-between">
          <div>
            <div className="p-4 border-b border-slate-800/80 bg-bench-900/40 flex items-center gap-2.5">
              <div className="w-8 h-8 rounded-xl bg-gradient-to-br from-cyan-500 to-blue-600 flex items-center justify-center text-white">
                <Layers className="w-4 h-4" />
              </div>
              <span className="text-sm font-bold tracking-tight text-slate-100 font-mono">
                DIGA SUITE
              </span>
            </div>
            <nav className="p-3 space-y-3" aria-label={t('nav.menuAria')}>
              {navGroups.length === 0 ? (
                <EmptyState compact title={t('nav.menuAria')} />
              ) : (
                navGroups.map((group, groupIdx) => {
                  const offset = getGroupStepOffset(navGroups, groupIdx);
                  return (
                    <div key={group.id} className="space-y-1">
                      <div className="px-2 text-[10px] font-mono uppercase tracking-wider text-slate-500">
                        {group.label}
                      </div>
                      {group.items.map((item, idx) => (
                        <NavTabButton
                          key={item.key}
                          item={item}
                          stepIndex={offset + idx}
                          isActive={currentView === item.key}
                          layout="vertical"
                          onSelect={() => {
                            onSelectView(item.key);
                            onOpenChange(false);
                          }}
                        />
                      ))}
                    </div>
                  );
                })
              )}
            </nav>
          </div>

          <div className="p-3 border-t border-slate-800/80 bg-bench-900/50">
            <div className="p-2.5 rounded-xl bg-slate-950 border border-slate-800/80 space-y-1.5 font-mono text-[11px]">
              <div className="flex items-center justify-between text-slate-400">
                <span className="flex items-center gap-1.5">
                  <Activity className="w-3.5 h-3.5 text-cyan-400" />
                  <span>{t('shell.targetRailLabel')}</span>
                </span>
                <span className="text-slate-200 font-bold">
                  {vddVolts > PICO_BROWNOUT_FLOOR_VOLTS
                    ? `${vddVolts.toFixed(2)} V`
                    : t('shell.targetRailZero')}
                </span>
              </div>
              <div className="flex items-center justify-between text-slate-400">
                <span>AM34</span>
                <span className={hardwareConnected && powered ? 'text-emerald-400' : 'text-amber-400'}>
                  {hardwareConnected && powered ? t('shell.coreHalted') : t('shell.coreStandby')}
                </span>
              </div>
              <div className="flex items-center justify-between text-slate-400">
                <span>{t('shell.spansionNorLabel')}</span>
                <span className="text-slate-200">{flashSizeMb} MB (TSOP48)</span>
              </div>
            </div>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  );
};
