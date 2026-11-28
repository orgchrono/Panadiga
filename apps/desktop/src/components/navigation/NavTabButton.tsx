import React from 'react';
import { Badge, Button } from '@/components/ui';
import { cn } from '@/lib/utils';
import type { NavItem } from './navGroups';

export const NavTabButton: React.FC<{
  readonly item: NavItem;
  readonly stepIndex: number;
  readonly isActive: boolean;
  readonly layout: 'horizontal' | 'vertical';
  readonly onSelect: () => void;
}> = ({ item, stepIndex, isActive, layout, onSelect }) => (
  <Button
    type="button"
    variant="ghost"
    data-testid={`nav-${item.key}`}
    onClick={onSelect}
    aria-current={isActive ? 'page' : undefined}
    className={cn(
      'border transition-colors font-mono',
      layout === 'horizontal'
        ? 'h-8 px-2.5 py-1 rounded-lg gap-1.5 shrink-0 whitespace-nowrap'
        : 'w-full h-auto justify-between px-3 py-2.5 rounded-xl text-left',
      isActive
        ? 'bg-cyan-500/10 text-cyan-300 border-cyan-500/40 hover:bg-cyan-500/15 hover:text-cyan-200 shadow-sm shadow-cyan-950/30'
        : 'text-slate-400 hover:text-slate-100 hover:bg-slate-900 border-transparent',
    )}
  >
    <div className="flex items-center gap-2 min-w-0">
      <span className="text-[10px] text-slate-500 font-bold shrink-0">
        {String(stepIndex + 1).padStart(2, '0')}
      </span>
      <span className={cn(isActive ? 'text-cyan-400' : 'text-slate-500', 'shrink-0')}>
        {item.icon}
      </span>
      <div className="truncate">
        <div className="text-xs font-semibold leading-tight">{item.label}</div>
        {layout === 'vertical' && (
          <div className="text-[10px] text-slate-500 truncate leading-tight font-sans">
            {item.sublabel}
          </div>
        )}
      </div>
    </div>
    {item.badge && (
      <Badge
        variant={item.badgeVariant}
        className={cn(
          'text-[10px] px-1.5 py-0 leading-4 shrink-0',
          layout === 'vertical' ? 'ml-2' : 'ml-0.5',
        )}
      >
        {item.badge}
      </Badge>
    )}
  </Button>
);
