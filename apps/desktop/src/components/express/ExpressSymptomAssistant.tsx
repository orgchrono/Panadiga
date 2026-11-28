import React from 'react';
import { ArrowRight, Cpu, Disc3, FolderArchive, Radio, Tv } from 'lucide-react';
import { Badge, Card, CardContent, CardDescription, CardHeader, CardTitle, EmptyState } from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';

export type ExpressMissionTabId =
  | 'mission-sd'
  | 'mission-u99'
  | 'mission-nor'
  | 'mission-vault'
  | 'mission-guided-setup';

interface SymptomSpec {
  readonly id: string;
  readonly testId: string;
  readonly targetTab: ExpressMissionTabId;
  readonly titleKey:
    | 'express.symptoms.u99Sd.title'
    | 'express.symptoms.u99Cable.title'
    | 'express.symptoms.tvHdd.title'
    | 'express.symptoms.norBackup.title'
    | 'express.symptoms.dvdVault.title';
  readonly descKey:
    | 'express.symptoms.u99Sd.desc'
    | 'express.symptoms.u99Cable.desc'
    | 'express.symptoms.tvHdd.desc'
    | 'express.symptoms.norBackup.desc'
    | 'express.symptoms.dvdVault.desc';
  readonly ctaKey:
    | 'express.symptoms.u99Sd.cta'
    | 'express.symptoms.u99Cable.cta'
    | 'express.symptoms.tvHdd.cta'
    | 'express.symptoms.norBackup.cta'
    | 'express.symptoms.dvdVault.cta';
  readonly icon: React.ReactNode;
}

const SYMPTOM_CARDS: readonly SymptomSpec[] = [
  {
    id: 'u99-sd',
    testId: 'express-symptom-u99-sd',
    targetTab: 'mission-sd',
    titleKey: 'express.symptoms.u99Sd.title',
    descKey: 'express.symptoms.u99Sd.desc',
    ctaKey: 'express.symptoms.u99Sd.cta',
    icon: <Disc3 className="w-4 h-4 text-emerald-400 shrink-0" />,
  },
  {
    id: 'u99-cable',
    testId: 'express-symptom-u99-cable',
    targetTab: 'mission-u99',
    titleKey: 'express.symptoms.u99Cable.title',
    descKey: 'express.symptoms.u99Cable.desc',
    ctaKey: 'express.symptoms.u99Cable.cta',
    icon: <Radio className="w-4 h-4 text-cyan-400 shrink-0" />,
  },
  {
    id: 'tv-hdd',
    testId: 'express-symptom-tv-hdd',
    targetTab: 'mission-guided-setup',
    titleKey: 'express.symptoms.tvHdd.title',
    descKey: 'express.symptoms.tvHdd.desc',
    ctaKey: 'express.symptoms.tvHdd.cta',
    icon: <Tv className="w-4 h-4 text-amber-400 shrink-0" />,
  },
  {
    id: 'nor-backup',
    testId: 'express-symptom-nor-backup',
    targetTab: 'mission-nor',
    titleKey: 'express.symptoms.norBackup.title',
    descKey: 'express.symptoms.norBackup.desc',
    ctaKey: 'express.symptoms.norBackup.cta',
    icon: <Cpu className="w-4 h-4 text-cyan-300 shrink-0" />,
  },
  {
    id: 'dvd-vault',
    testId: 'express-symptom-dvd-vault',
    targetTab: 'mission-vault',
    titleKey: 'express.symptoms.dvdVault.title',
    descKey: 'express.symptoms.dvdVault.desc',
    ctaKey: 'express.symptoms.dvdVault.cta',
    icon: <FolderArchive className="w-4 h-4 text-emerald-300 shrink-0" />,
  },
];

export interface ExpressSymptomAssistantProps {
  readonly activeTab: string;
  readonly onSelectTab: (tab: ExpressMissionTabId) => void;
}

export const ExpressSymptomAssistant: React.FC<ExpressSymptomAssistantProps> = ({
  activeTab,
  onSelectTab,
}) => {
  const { t } = useTranslation();

  return (
    <Card
      data-testid="express-symptom-assistant"
      className="border-slate-800 bg-bench-900/85 shadow-lg"
    >
      <CardHeader className="pb-3">
        <CardTitle className="text-sm font-mono text-slate-100">
          {t('express.symptoms.title')}
        </CardTitle>
        <CardDescription className="text-xs">{t('express.symptoms.subtitle')}</CardDescription>
      </CardHeader>
      <CardContent>
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-5 gap-2.5">
          {SYMPTOM_CARDS.length === 0 ? (
            <EmptyState compact title={t('express.symptoms.subtitle')} />
          ) : (
            SYMPTOM_CARDS.map(card => {
              const isActive = activeTab === card.targetTab;
              return (
                <button
                  key={card.id}
                  type="button"
                  data-testid={card.testId}
                  aria-pressed={isActive}
                  onClick={() => onSelectTab(card.targetTab)}
                  className={
                    isActive
                      ? 'text-left rounded-xl border border-emerald-500/60 bg-emerald-500/10 p-3 flex flex-col justify-between gap-2 transition-colors'
                      : 'text-left rounded-xl border border-slate-800 bg-slate-950/70 hover:border-cyan-500/40 p-3 flex flex-col justify-between gap-2 transition-colors'
                  }
                >
                  <div className="space-y-1">
                    <div className="flex items-center gap-1.5 font-mono text-xs font-bold text-slate-100">
                      {card.icon}
                      <span>{t(card.titleKey)}</span>
                    </div>
                    <p className="text-[11px] text-slate-400 leading-snug">{t(card.descKey)}</p>
                  </div>
                  <div className="flex items-center justify-between pt-1">
                    <Badge variant={isActive ? 'success' : 'secondary'} className="text-[10px] font-mono">
                      {t(card.ctaKey)}
                    </Badge>
                    <ArrowRight className="w-3.5 h-3.5 text-slate-400" />
                  </div>
                </button>
              );
            })
          )}
        </div>
      </CardContent>
    </Card>
  );
};
