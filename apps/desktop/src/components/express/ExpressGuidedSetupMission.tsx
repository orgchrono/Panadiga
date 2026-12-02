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
import { DEFAULT_DIGA_MODEL_ID } from '@/constants';
import { useTranslation } from '@/i18n/useTranslation';
import { GuidedReplacementHddCard, type GuidedReplacementHddCardProps } from './GuidedReplacementHddCard';
import { GuidedTvAndTbcCard, type GuidedTvAndTbcCardProps } from './GuidedTvAndTbcCard';

export type ExpressGuidedSetupMissionProps = GuidedTvAndTbcCardProps &
  GuidedReplacementHddCardProps & {
    readonly selectedModel?: string;
  };

export const ExpressGuidedSetupMission: React.FC<ExpressGuidedSetupMissionProps> = props => {
  const { t } = useTranslation();
  const modelLabel = props.selectedModel?.trim() || DEFAULT_DIGA_MODEL_ID;

  return (
    <Card data-testid="express-mission-guided" className="border-slate-800 bg-bench-900/90 shadow-xl">
      <CardHeader>
        <div className="flex flex-wrap items-start justify-between gap-2">
          <div>
            <CardTitle className="flex items-center gap-2 text-base text-slate-100">
              <Tv className="w-5 h-5 text-amber-400" />
              <span>{t('express.guidedSetup.title')}</span>
            </CardTitle>
            <CardDescription className="mt-1">
              {t('express.guidedSetup.desc', { model: modelLabel })}
            </CardDescription>
          </div>
          <Badge variant="success" className="font-mono text-[10px]">
            {t('express.guidedSetup.badgeSafe')}
          </Badge>
        </div>
      </CardHeader>

      <CardContent>
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          <GuidedTvAndTbcCard
            tvStandard={props.tvStandard}
            onChangeTvStandard={props.onChangeTvStandard}
            mainInputPath={props.mainInputPath}
            onChangeMainInputPath={props.onChangeMainInputPath}
            tvBusy={props.tvBusy}
            tvAudit={props.tvAudit}
            tvTbcResult={props.tvTbcResult}
            tvError={props.tvError}
            onInspectTv={props.onInspectTv}
            onApplyTbcFix={props.onApplyTbcFix}
          />
          <GuidedReplacementHddCard
            safeDisks={props.safeDisks}
            disksLoading={props.disksLoading}
            selectedDiskPath={props.selectedDiskPath}
            onChangeDiskPath={props.onChangeDiskPath}
            confirmToken={props.confirmToken}
            onChangeConfirmToken={props.onChangeConfirmToken}
            expectedToken={props.expectedToken}
            hddBusy={props.hddBusy}
            hddProgress={props.hddProgress}
            hddReport={props.hddReport}
            hddError={props.hddError}
            onRefreshDisks={props.onRefreshDisks}
            onFlashSafeHdd={props.onFlashSafeHdd}
          />
        </div>
      </CardContent>
    </Card>
  );
};
