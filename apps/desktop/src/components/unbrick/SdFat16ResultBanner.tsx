import React from 'react';
import { CheckCircle2 } from 'lucide-react';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';
import type { SdCardCreatorReport, SdUnbrickKitReport } from '@/models';

export interface SdFat16ResultBannerProps {
  readonly fat16Error: string | null;
  readonly fat16Report: SdCardCreatorReport | null;
  readonly kitError: string | null;
  readonly kitResult: SdUnbrickKitReport | null;
  readonly kitSuccess: string | null;
}

export const SdFat16ResultBanner: React.FC<SdFat16ResultBannerProps> = ({
  fat16Error,
  fat16Report,
  kitError,
  kitResult,
  kitSuccess,
}) => {
  const { t } = useTranslation();

  return (
    <>
      {fat16Error && (
        <Alert variant="destructive">
          <AlertDescription>{fat16Error}</AlertDescription>
        </Alert>
      )}
      {fat16Report && (
        <Alert variant="success" data-testid="unbrick-sd-fat16-result">
          <CheckCircle2 className="w-4 h-4 shrink-0 text-emerald-400" />
          <div className="space-y-0.5 min-w-0">
            <AlertTitle>{t('express.sdMission.successTitle')}</AlertTitle>
            <AlertDescription className="font-mono text-[11px] break-all">
              {fat16Report.target} • {t('express.sdMission.badgeFat16')} • SHA-256:{' '}
              {fat16Report.image_sha256}
            </AlertDescription>
          </div>
        </Alert>
      )}
      {kitError && (
        <Alert variant="destructive">
          <AlertTitle>{t('unbrick.sdKit.errorTitle')}</AlertTitle>
          <AlertDescription>{kitError}</AlertDescription>
        </Alert>
      )}
      {kitResult && (
        <Alert variant="success">
          <CheckCircle2 className="w-4 h-4 shrink-0 text-emerald-400" />
          <div className="space-y-1 min-w-0">
            <AlertTitle>{kitSuccess ?? t('unbrick.sdKit.successTitle')}</AlertTitle>
            <AlertDescription className="font-mono text-[11px] break-all">
              DIGADIAG: {kitResult.digadiag_path} ({kitResult.bgo_mode_applied})
              {kitResult.pana_sd_path && ` | PANA__SD: ${kitResult.pana_sd_path}`}
            </AlertDescription>
          </div>
        </Alert>
      )}
    </>
  );
};
