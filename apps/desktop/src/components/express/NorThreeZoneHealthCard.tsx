import React from 'react';
import { EmptyState } from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';
import type { Eh55BgoAuditReport, NvramCleanReport } from '@/models';

export interface NorThreeZoneHealthCardProps {
  readonly hasAudit: boolean;
  readonly norAuditNvram: NvramCleanReport | null;
  readonly norAuditBgo: Eh55BgoAuditReport | null;
}

export const NorThreeZoneHealthCard: React.FC<NorThreeZoneHealthCardProps> = ({
  hasAudit,
  norAuditNvram,
  norAuditBgo,
}) => {
  const { t } = useTranslation();
  const nvramDirty = (norAuditNvram?.nvram_non_ff_bytes ?? 0) > 0;
  const bgoHealthy = norAuditBgo?.healthy ?? true;

  if (!hasAudit) {
    return <EmptyState compact title={t('express.norMission.emptyHealth')} />;
  }

  return (
    <div className="space-y-2 text-xs">
      <div className="rounded-lg border border-emerald-500/30 bg-emerald-950/20 p-2.5">
        <div className="font-mono font-bold text-emerald-300">
          {t('express.norMission.zoneIplTitle')}
        </div>
        <div className="text-slate-300">{t('express.norMission.zoneIplOk')}</div>
      </div>
      <div
        className={
          bgoHealthy
            ? 'rounded-lg border border-emerald-500/30 bg-emerald-950/20 p-2.5'
            : 'rounded-lg border border-amber-500/40 bg-amber-950/20 p-2.5'
        }
      >
        <div className="font-mono font-bold text-slate-100">
          {t('express.norMission.zoneBgoTitle')}
        </div>
        <div className="text-slate-300">
          {bgoHealthy
            ? t('express.norMission.zoneBgoOk', {
                p2: norAuditBgo?.p2_present_ids.length ?? 0,
                corrupt: norAuditBgo?.corrupt_sas.length ?? 0,
              })
            : t('express.norMission.zoneBgoWarn', {
                corrupt: norAuditBgo?.corrupt_sas.length ?? 0,
                missing: norAuditBgo?.p2_missing_ids.length ?? 0,
              })}
        </div>
      </div>
      <div
        className={
          nvramDirty
            ? 'rounded-lg border border-rose-500/40 bg-rose-950/20 p-2.5'
            : 'rounded-lg border border-emerald-500/30 bg-emerald-950/20 p-2.5'
        }
      >
        <div className="font-mono font-bold text-slate-100">
          {t('express.norMission.zoneNvramTitle')}
        </div>
        <div className="text-slate-300">
          {nvramDirty
            ? t('express.norMission.zoneNvramWarn', {
                bytes: norAuditNvram?.nvram_non_ff_bytes ?? 0,
              })
            : t('express.norMission.zoneNvramOk')}
        </div>
      </div>
    </div>
  );
};
