import React from 'react';
import {
  Activity,
  Binary,
  BookOpen,
  Cpu,
  HardDrive,
  Layers,
  LayoutDashboard,
  Lock,
  Radio,
  Settings,
  ShieldAlert,
  Smartphone,
} from 'lucide-react';
import { isAndroidCommanderEnabled } from '@/config/platform';
import type { TranslationKey } from '@/i18n/translations';
import type { ViewKey } from '@/models';

export interface SidebarProps {
  currentView: ViewKey;
  onSelectView: (view: ViewKey) => void;
  vddVolts?: number;
  minVddThreshold?: number;
  hardwareConnected?: boolean;
  nvramCleaned?: boolean;
  indexedManualsCount?: number | null;
  flashSizeMb?: number;
}

export type BadgeVariant =
  | 'default'
  | 'secondary'
  | 'success'
  | 'warning'
  | 'destructive'
  | 'outline';

export interface NavItem {
  readonly key: ViewKey;
  readonly label: string;
  readonly sublabel: string;
  readonly icon: React.ReactNode;
  readonly badge?: string;
  readonly badgeVariant?: BadgeVariant;
}

export interface NavDomainGroup {
  readonly id: string;
  readonly label: string;
  readonly items: readonly NavItem[];
}

export function buildNavGroups(
  t: (key: TranslationKey, options?: Record<string, unknown>) => string,
  vddVolts: number,
  powered: boolean,
  nvramCleaned: boolean,
  indexedManualsCount: number | null,
): readonly NavDomainGroup[] {
  const showIr =
    (import.meta.env.MODE === 'android' || !import.meta.env.PROD) && isAndroidCommanderEnabled();
  return [
    {
      id: 'storage',
      label: t('nav.groups.storage'),
      items: [
        {
          key: 'dashboard',
          label: t('nav.dashboard'),
          sublabel: t('nav.dashboard.sub'),
          icon: <LayoutDashboard className="w-3.5 h-3.5" />,
        },
        {
          key: 'hdd',
          label: t('nav.hdd'),
          sublabel: t('nav.hdd.sub'),
          icon: <HardDrive className="w-3.5 h-3.5" />,
          badge: '100 MB',
          badgeVariant: 'default',
        },
      ],
    },
    {
      id: 'nvram',
      label: t('nav.groups.nvram'),
      items: [
        {
          key: 'nvram',
          label: t('nav.nvram'),
          sublabel: t('nav.nvram.sub'),
          icon: <Cpu className="w-3.5 h-3.5" />,
          badge: nvramCleaned ? t('nav.nvram.badgeClean') : 'U99',
          badgeVariant: nvramCleaned ? 'success' : 'destructive',
        },
      ],
    },
    {
      id: 'sdCrypto',
      label: t('nav.groups.sdCrypto'),
      items: [
        {
          key: 'unbrick',
          label: t('nav.unbrick'),
          sublabel: t('nav.unbrick.sub'),
          icon: <ShieldAlert className="w-3.5 h-3.5" />,
          badge: 'UNBRICK',
          badgeVariant: 'success',
        },
        {
          key: 'frmcrypto',
          label: t('nav.frmcrypto'),
          sublabel: t('nav.frmcrypto.sub'),
          icon: <Lock className="w-3.5 h-3.5" />,
          badge: '7.999b',
          badgeVariant: 'secondary',
        },
      ],
    },
    {
      id: 'picoProbe',
      label: t('nav.groups.picoProbe'),
      items: [
        {
          key: 'picobench',
          label: t('nav.picobench'),
          sublabel: t('nav.picobench.sub'),
          icon: <Radio className="w-3.5 h-3.5" />,
          badge: `${vddVolts.toFixed(1)}V`,
          badgeVariant: powered ? 'success' : 'warning',
        },
        {
          key: 'ssotstudio',
          label: t('nav.ssotstudio'),
          sublabel: t('nav.ssotstudio.sub'),
          icon: <Layers className="w-3.5 h-3.5" />,
          badge: 'DigaOS',
          badgeVariant: 'secondary',
        },
        {
          key: 'siliconexplorer',
          label: t('nav.siliconexplorer'),
          sublabel: t('nav.siliconexplorer.sub'),
          icon: <Activity className="w-3.5 h-3.5" />,
          badge: 'ndb>',
          badgeVariant: 'warning',
        },
        ...(showIr
          ? [
              {
                key: 'ircommander' as const,
                label: t('nav.ircommander'),
                sublabel: t('nav.ircommander.sub'),
                icon: <Smartphone className="w-3.5 h-3.5" />,
                badge: 'IR APK',
                badgeVariant: 'default' as const,
              },
            ]
          : []),
      ],
    },
    {
      id: 'forensicsDocs',
      label: t('nav.groups.forensicsDocs'),
      items: [
        {
          key: 'hexinspector',
          label: t('nav.hexinspector'),
          sublabel: t('nav.hexinspector.sub'),
          icon: <Binary className="w-3.5 h-3.5" />,
        },
        {
          key: 'manuals',
          label: t('nav.manuals'),
          sublabel: t('nav.manuals.subDynamic', { count: String(indexedManualsCount ?? '--') }),
          icon: <BookOpen className="w-3.5 h-3.5" />,
          badge: `${indexedManualsCount ?? '--'}`,
          badgeVariant: 'secondary',
        },
        {
          key: 'settings',
          label: t('nav.settings'),
          sublabel: t('nav.settings.sub'),
          icon: <Settings className="w-3.5 h-3.5" />,
        },
      ],
    },
  ];
}

export function getGroupStepOffset(groups: readonly NavDomainGroup[], groupIdx: number): number {
  return groups.slice(0, groupIdx).reduce((sum, group) => sum + group.items.length, 0);
}
