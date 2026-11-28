import React from 'react';
import { Layers, Palette } from 'lucide-react';
import { Badge, Button, Card, CardContent, CardHeader, CardTitle } from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';
import type { DigaOsMenuSpec, DigaOsThemeSpec } from '@/models/generated/digaos';
import { rgb565ToCssHex } from '@/utils/formatters';

const SWATCH_PX = 20;

export interface StudioMenusAndThemesGridProps {
  readonly menus: readonly DigaOsMenuSpec[];
  readonly themes: readonly DigaOsThemeSpec[];
  readonly selectedMenuId: string;
  readonly onSelectMenuId: (id: string) => void;
}

export const StudioMenusAndThemesGrid: React.FC<StudioMenusAndThemesGridProps> = ({
  menus,
  themes,
  selectedMenuId,
  onSelectMenuId,
}) => {
  const { t } = useTranslation();
  const activeMenu = menus.find(m => m.id === selectedMenuId) ?? menus[0];

  return (
    <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Layers className="w-4 h-4 text-cyan-400" />
            <span>{t('studio.menusSection')}</span>
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-3">
          {menus.length === 0 ? (
            <div className="text-xs text-slate-500">{t('studio.emptyMenus')}</div>
          ) : (
            <div className="flex flex-wrap gap-1.5">
              {menus.map(menu => (
                <Button
                  key={menu.id}
                  type="button"
                  size="sm"
                  variant={menu.id === activeMenu?.id ? 'default' : 'outline'}
                  onClick={() => onSelectMenuId(menu.id)}
                >
                  {menu.id} ({t('studio.itemsLabel', { count: menu.items.length })})
                </Button>
              ))}
            </div>
          )}
          <div className="space-y-1.5 text-xs">
            {!activeMenu || activeMenu.items.length === 0 ? (
              <div className="text-xs text-slate-500">{t('studio.emptyMenus')}</div>
            ) : (
              activeMenu.items.map(item => (
                <div
                  key={item.id}
                  className="flex items-center justify-between px-3 py-2 rounded-lg bg-slate-950/90 border border-slate-800"
                >
                  <div>
                    <div className="font-semibold text-slate-200">{item.command}</div>
                    <div className="text-[11px] text-slate-500">{item.label_key}</div>
                  </div>
                  <Badge variant={item.requires_unlock ? 'destructive' : 'secondary'}>
                    {`T${item.min_safety_tier}${item.requires_unlock ? ' UNLOCK' : ''}`}
                  </Badge>
                </div>
              ))
            )}
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Palette className="w-4 h-4 text-amber-400" />
            <span>{t('studio.themesSection')}</span>
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-3 text-xs">
          {themes.map(theme => (
            <div
              key={theme.id}
              className="p-3 rounded-lg bg-slate-950/90 border border-slate-800 flex items-center justify-between gap-3"
            >
              <div className="space-y-1">
                <div className="font-semibold text-slate-100">{theme.id}</div>
                <div className="text-[11px] text-slate-400">
                  {t('studio.overscanLabel', { px: theme.overscan_px, font: theme.osd_font_mode })}
                </div>
              </div>
              <div className="flex items-center gap-2">
                {([
                  ['bg', theme.bg_rgb565],
                  ['fg', theme.fg_rgb565],
                  ['acc', theme.accent_rgb565],
                  ['dng', theme.danger_rgb565],
                ] as const).map(([role, hex]) => (
                  <svg
                    key={`${theme.id}-${role}`}
                    aria-hidden="true"
                    className="w-5 h-5 rounded border border-slate-700 shrink-0"
                    viewBox={`0 0 ${SWATCH_PX} ${SWATCH_PX}`}
                  >
                    <rect width={SWATCH_PX} height={SWATCH_PX} fill={rgb565ToCssHex(hex)} />
                  </svg>
                ))}
                <Badge variant="secondary">{`C=${theme.contrast_level}%`}</Badge>
              </div>
            </div>
          ))}
        </CardContent>
      </Card>
    </div>
  );
};
