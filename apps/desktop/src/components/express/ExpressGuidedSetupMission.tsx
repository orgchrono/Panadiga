import React from 'react';
import { Tv } from 'lucide-react';
import {
  Badge,
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';
import { GuidedReplacementHddCard, type GuidedReplacementHddCardProps } from './GuidedReplacementHddCard';
import { GuidedTvAndTbcCard, type GuidedTvAndTbcCardProps } from './GuidedTvAndTbcCard';

export type ExpressGuidedSetupMissionProps = GuidedTvAndTbcCardProps & GuidedReplacementHddCardProps;

export const ExpressGuidedSetupMission: React.FC<ExpressGuidedSetupMissionProps> = props => {
  const { t } = useTranslation();

  return (
    <Card data-testid="express-mission-guided" className="border-slate-800 bg-bench-900/90 shadow-xl">
      <CardHeader>
        <div className="flex flex-wrap items-start justify-between gap-2">
          <div>
            <CardTitle className="flex items-center gap-2 text-base text-slate-100">
              <Tv className="w-5 h-5 text-amber-400" />
              <span>{t('express.guidedSetup.title')}</span>
            </CardTitle>
            <CardDescription className="mt-1">{t('express.guidedSetup.desc')}</CardDescription>
          </div>
          <Badge variant="success" className="font-mono text-[10px]">
            {t('express.guidedSetup.badgeSafe')}
          </Badge>
        </div>
      </CardHeader>

      <CardContent>
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          <GuidedTvAndTbcCard {...props} />
          <GuidedReplacementHddCard {...props} />
        </div>
      </CardContent>
    </Card>
  );
};
