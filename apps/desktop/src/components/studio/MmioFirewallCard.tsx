import React from 'react';
import { AlertTriangle, CheckCircle2, Save, ShieldCheck } from 'lucide-react';
import {
  Alert,
  AlertDescription,
  AlertTitle,
  Button,
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';

const MIN_CONTRAST_INPUT = 1;
const MAX_CONTRAST_INPUT = 100;

export interface MmioFirewallCardProps {
  readonly mmioInput: string;
  readonly onChangeMmioInput: (next: string) => void;
  readonly contrastValue: string;
  readonly onChangeContrastValue: (next: string) => void;
  readonly busy: boolean;
  readonly validationError: string | null;
  readonly validationStatus: string | null;
  readonly saveMessage: string | null;
  readonly onValidateMmioProbe: () => void;
  readonly onSaveConfiguration: () => void;
}

export const MmioFirewallCard: React.FC<MmioFirewallCardProps> = ({
  mmioInput,
  onChangeMmioInput,
  contrastValue,
  onChangeContrastValue,
  busy,
  validationError,
  validationStatus,
  saveMessage,
  onValidateMmioProbe,
  onSaveConfiguration,
}) => {
  const { t } = useTranslation();

  return (
    <Card>
      <CardHeader>
        <CardTitle className="flex items-center gap-2">
          <ShieldCheck className="w-4 h-4 text-emerald-400" />
          <span>{t('studio.mmioFirewallTitle')}</span>
        </CardTitle>
        <CardDescription>{t('silicon.barriersNote')}</CardDescription>
      </CardHeader>
      <CardContent className="space-y-4">
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div className="space-y-1.5">
            <label htmlFor="ssotstudio-mmio-input" className="text-xs text-slate-300 block">
              {t('studio.mmioInputLabel')}
            </label>
            <div className="flex items-center gap-2">
              <input
                id="ssotstudio-mmio-input"
                data-testid="ssotstudio-mmio-input"
                type="text"
                value={mmioInput}
                onChange={e => onChangeMmioInput(e.target.value)}
                className="flex-1 px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-xs text-slate-100 focus:outline-none focus:border-cyan-500"
              />
              <Button
                type="button"
                size="sm"
                variant="outline"
                data-testid="ssotstudio-validate-btn"
                disabled={busy}
                onClick={onValidateMmioProbe}
              >
                {busy ? t('studio.validating') : t('studio.validateBtn')}
              </Button>
            </div>
          </div>

          <div className="space-y-1.5">
            <label htmlFor="ssotstudio-theme-contrast-input" className="text-xs text-slate-300 block">
              {t('studio.contrastInputLabel')}
            </label>
            <div className="flex items-center gap-2">
              <input
                id="ssotstudio-theme-contrast-input"
                data-testid="ssotstudio-theme-contrast-input"
                type="number"
                min={MIN_CONTRAST_INPUT}
                max={MAX_CONTRAST_INPUT}
                value={contrastValue}
                onChange={e => onChangeContrastValue(e.target.value)}
                className="w-28 px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-xs text-slate-100 focus:outline-none focus:border-cyan-500"
              />
              <Button
                type="button"
                size="sm"
                data-testid="ssotstudio-save-btn"
                disabled={busy}
                onClick={onSaveConfiguration}
              >
                <Save className="w-3.5 h-3.5 mr-1.5" />
                <span>{busy ? t('studio.saving') : t('studio.saveBtn')}</span>
              </Button>
            </div>
          </div>
        </div>

        {validationError && (
          <Alert variant="destructive" data-testid="ssotstudio-validation-error">
            <AlertTriangle className="w-4 h-4" />
            <AlertTitle>{t('studio.firewallBlockedTitle')}</AlertTitle>
            <AlertDescription>{validationError}</AlertDescription>
          </Alert>
        )}
        {validationStatus && (
          <Alert data-testid="ssotstudio-validation-ok">
            <CheckCircle2 className="w-4 h-4 text-emerald-400" />
            <AlertTitle>{t('studio.verifiedLabel')}</AlertTitle>
            <AlertDescription>{validationStatus}</AlertDescription>
          </Alert>
        )}
        {saveMessage && (
          <Alert data-testid="ssotstudio-save-banner">
            <CheckCircle2 className="w-4 h-4 text-cyan-400" />
            <AlertTitle>{t('studio.contractHashLabel')}</AlertTitle>
            <AlertDescription>{saveMessage}</AlertDescription>
          </Alert>
        )}
      </CardContent>
    </Card>
  );
};
