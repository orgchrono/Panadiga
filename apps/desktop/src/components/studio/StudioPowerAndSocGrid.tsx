import React from 'react';
import { Cpu, Zap } from 'lucide-react';
import { Badge, Card, CardContent, CardHeader, CardTitle, EmptyState } from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';
import type { DigaOsPowerProfileSpec, DigaOsSocTargetSpec } from '@/models/generated/digaos';

const MILLIVOLTS_PER_VOLT = 1000;

export interface StudioPowerAndSocGridProps {
  readonly powerProfiles: readonly DigaOsPowerProfileSpec[];
  readonly socTargets: readonly DigaOsSocTargetSpec[];
}

export const StudioPowerAndSocGrid: React.FC<StudioPowerAndSocGridProps> = ({
  powerProfiles,
  socTargets,
}) => {
  const { t } = useTranslation();

  return (
    <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Zap className="w-4 h-4 text-emerald-400" />
            <span>{t('studio.powerSection')}</span>
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-3 text-xs">
          {powerProfiles.length === 0 ? (
            <EmptyState compact title={t('studio.emptyMenus')} />
          ) : (
            powerProfiles.map(profile => (
              <div
                key={profile.id}
                className="p-3 rounded-lg bg-slate-950/90 border border-slate-800 space-y-1.5"
              >
                <div className="flex items-center justify-between">
                  <span className="font-bold text-slate-100">{profile.id}</span>
                  <Badge variant={profile.unlock_required ? 'warning' : 'success'}>
                    {t('studio.powerBaudUdmaBadge', {
                      baud: profile.uart_baud,
                      udma: profile.sata_udma_mode,
                    })}
                  </Badge>
                </div>
                <div className="text-[11px] text-slate-400">
                  {t('studio.powerRowSummary', {
                    soc: profile.soc_core_id,
                    tbc: profile.tbc_mode,
                    fs0: profile.aiof_fs0_mode,
                    count: profile.allowed_mmio_writes.length,
                  })}
                </div>
              </div>
            ))
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Cpu className="w-4 h-4 text-cyan-400" />
            <span>{t('studio.socSection')}</span>
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-2.5 text-xs">
          {socTargets.length === 0 ? (
            <EmptyState compact title={t('studio.emptyMenus')} />
          ) : (
            socTargets.map(soc => (
              <div
                key={soc.soc_core_id}
                className="p-3 rounded-lg bg-slate-950/90 border border-slate-800 flex items-center justify-between gap-2"
              >
                <div>
                  <div className="font-bold text-slate-100">
                    {`${soc.isa} (${soc.soc_id.toUpperCase()})`}
                  </div>
                  <div className="text-[11px] text-slate-400">
                    {t('studio.socRowSub', {
                      coreId: soc.soc_core_id,
                      volts: (soc.logic_voltage_mv / MILLIVOLTS_PER_VOLT).toFixed(1),
                      endian: soc.is_big_endian ? 'BE' : 'LE',
                    })}
                  </div>
                </div>
                <Badge variant={soc.mmio_verified ? 'success' : 'secondary'}>
                  {soc.mmio_verified ? t('studio.verifiedLabel') : t('studio.unverifiedLabel')}
                </Badge>
              </div>
            ))
          )}
        </CardContent>
      </Card>
    </div>
  );
};
