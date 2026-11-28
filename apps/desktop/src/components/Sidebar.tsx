import React from 'react';
import { Layers } from 'lucide-react';
import { useTranslation } from '@/i18n/useTranslation';
import type { ViewKey } from '@/models';
import { isTargetPowered } from '@/utils/formatters';
import {
  buildNavGroups,
  getGroupStepOffset,
  type SidebarProps,
} from './navigation/navGroups';
import { NavTabButton } from './navigation/NavTabButton';
import { MobileSidebarDrawer, type MobileSidebarDrawerProps } from './navigation/MobileSidebarDrawer';

export type { MobileSidebarDrawerProps, SidebarProps, ViewKey };
export { MobileSidebarDrawer };

export const Sidebar: React.FC<SidebarProps> = ({
  currentView,
  onSelectView,
  vddVolts = 0.0,
  minVddThreshold,
  nvramCleaned = false,
  indexedManualsCount = null,
}) => {
  const { t } = useTranslation();
  const powered = isTargetPowered(vddVolts, minVddThreshold);
  const navGroups = buildNavGroups(t, vddVolts, powered, nvramCleaned, indexedManualsCount);

  return (
    <div className="hidden lg:block w-full bg-bench-950/95 border-b border-slate-800 px-3 py-1.5 select-none shrink-0">
      <div className="flex items-center gap-3">
        <div className="flex items-center gap-2 pr-3 border-r border-slate-800 shrink-0">
          <div className="w-7 h-7 rounded-lg bg-gradient-to-br from-cyan-500 to-blue-600 flex items-center justify-center shadow shadow-cyan-950 text-white">
            <Layers className="w-4 h-4" />
          </div>
          <h1 className="text-xs font-bold tracking-tight text-slate-100 font-mono whitespace-nowrap">
            DIGA SUITE
          </h1>
        </div>
        <nav
          aria-label={t('nav.menuAria')}
          className="flex items-center gap-1.5 overflow-x-auto scrollbar-thin scrollbar-thumb-slate-800 flex-1 min-w-0 py-0.5"
        >
          {navGroups.length === 0 ? (
            <span className="text-xs text-slate-500 px-2">{t('nav.empty')}</span>
          ) : (
            navGroups.map((group, groupIdx) => {
              const offset = getGroupStepOffset(navGroups, groupIdx);
              return (
                <fieldset
                  key={group.id}
                  data-testid={`nav-group-${group.id}`}
                  aria-label={group.label}
                  className="flex items-center gap-1 pr-2 mr-1 m-0 p-0 border-0 border-r border-slate-800/80 last:border-r-0 last:pr-0 last:mr-0 shrink-0"
                >
                  <span className="text-[9px] font-mono uppercase tracking-wider text-slate-500 px-1 shrink-0">
                    {group.label}
                  </span>
                  {group.items.map((item, idx) => (
                    <NavTabButton
                      key={item.key}
                      item={item}
                      stepIndex={offset + idx}
                      isActive={currentView === item.key}
                      layout="horizontal"
                      onSelect={() => onSelectView(item.key)}
                    />
                  ))}
                </fieldset>
              );
            })
          )}
        </nav>
      </div>
    </div>
  );
};
