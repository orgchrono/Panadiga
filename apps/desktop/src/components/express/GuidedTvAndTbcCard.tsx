import React from 'react';
import { CheckCircle2, Loader2, ShieldCheck, Tv } from 'lucide-react';
import {
  Alert,
  AlertDescription,
  AlertTitle,
  Button,
  EmptyState,
  Input,
  Select,
} from '@/components/ui';
import type { TvStandardSlug } from '@/constants';
import { useTranslation } from '@/i18n/useTranslation';
import type { ApplyMainTbcBypassesResponse, TvCalibrationBundleReport } from '@/models';

function parseTvStandardSelection(raw: string): TvStandardSlug {
  if (raw === 'pal_m') return 'pal_m';
  if (raw === 'pal') return 'pal';
  return 'ntsc';
}

function formatTvPresetLabel(
  preset: string,
  t: ReturnType<typeof useTranslation>['t'],
): string {
  const lower = preset.toLowerCase();
  if (lower.includes('pal_m')) return t('express.guidedSetup.stdPalM');
  if (lower.includes('ntsc')) return t('express.guidedSetup.stdNtsc');
  if (lower.includes('pal')) return t('express.guidedSetup.stdPal');
  return preset;
}

export interface GuidedTvAndTbcCardProps {
  readonly tvStandard: TvStandardSlug;
  readonly onChangeTvStandard: (next: TvStandardSlug) => void;
  readonly mainInputPath?: string;
  readonly onChangeMainInputPath?: (next: string) => void;
  readonly tvBusy: boolean;
  readonly tvAudit: TvCalibrationBundleReport | null;
  readonly tvTbcResult: ApplyMainTbcBypassesResponse | null;
  readonly tvError: string | null;
  readonly onInspectTv: () => void;
  readonly onApplyTbcFix: () => void;
}

export const GuidedTvAndTbcCard: React.FC<GuidedTvAndTbcCardProps> = ({
  tvStandard,
  onChangeTvStandard,
  mainInputPath = '',
  onChangeMainInputPath,
  tvBusy,
  tvAudit,
  tvTbcResult,
  tvError,
  onInspectTv,
  onApplyTbcFix,
}) => {
  const { t } = useTranslation();
  const cowSavedPath = tvTbcResult?.cowOutputPath ?? tvTbcResult?.mainPatchReport?.output_path ?? null;

  return (
    <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-4 space-y-3">
      <div className="flex items-center gap-2">
        <Tv className="w-4 h-4 text-cyan-400" />
        <h3 className="text-xs font-mono font-bold text-cyan-300">
          {t('express.guidedSetup.tvCardTitle')}
        </h3>
      </div>
      <p className="text-[11px] text-slate-400">{t('express.guidedSetup.tvCardDesc')}</p>

      <div className="space-y-1.5">
        <label htmlFor="express-guided-tv-std" className="text-[11px] font-mono text-slate-300 block">
          {t('express.guidedSetup.tvStandardLabel')}
        </label>
        <Select
          id="express-guided-tv-std"
          aria-label={t('express.guidedSetup.tvStandardLabel')}
          data-testid="express-guided-tv-standard-select"
          value={tvStandard}
          onChange={e => onChangeTvStandard(parseTvStandardSelection(e.target.value))}
        >
          <option value="pal_m">{t('express.guidedSetup.stdPalM')}</option>
          <option value="ntsc">{t('express.guidedSetup.stdNtsc')}</option>
          <option value="pal">{t('express.guidedSetup.stdPal')}</option>
        </Select>
      </div>

      {onChangeMainInputPath && (
        <div className="space-y-1.5">
          <label htmlFor="express-guided-main-path" className="text-[11px] font-mono text-slate-300 block">
            {t('express.guidedSetup.mainPathLabel')}
          </label>
          <Input
            id="express-guided-main-path"
            data-testid="express-guided-main-path-input"
            value={mainInputPath}
            onChange={e => onChangeMainInputPath(e.target.value)}
            placeholder={t('express.guidedSetup.mainPathPlaceholder')}
            className="text-xs font-mono"
          />
        </div>
      )}

      <div className="flex flex-wrap gap-2">
        <Button
          type="button"
          variant="outline"
          data-testid="express-guided-tv-inspect-btn"
          disabled={tvBusy}
          onClick={onInspectTv}
          className="flex-1 gap-1.5"
        >
          {tvBusy ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <ShieldCheck className="w-3.5 h-3.5" />}
          <span>{tvBusy ? t('express.guidedSetup.tvWorkingBtn') : t('express.guidedSetup.inspectTvBtn')}</span>
        </Button>
        <Button
          type="button"
          variant="emerald"
          data-testid="express-guided-tv-apply-btn"
          disabled={tvBusy}
          onClick={onApplyTbcFix}
          className="flex-1 gap-1.5"
        >
          {tvBusy ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Tv className="w-3.5 h-3.5" />}
          <span>{t('express.guidedSetup.applyTbcBtn')}</span>
        </Button>
      </div>

      {tvError && (
        <Alert variant="destructive" className="py-2">
          <AlertDescription className="text-xs font-mono">{tvError}</AlertDescription>
        </Alert>
      )}

      {!tvAudit && !tvTbcResult && <EmptyState compact title={t('express.guidedSetup.tvEmptyHint')} />}

      {tvAudit && (
        <div
          data-testid="express-guided-tv-audit"
          className="rounded-lg border border-cyan-500/30 bg-cyan-500/10 p-2.5 text-[11px] font-mono text-cyan-200"
        >
          {t('express.guidedSetup.tvAuditReady', {
            preset: formatTvPresetLabel(tvAudit.profile.preset, t),
            chassis: tvAudit.profile.chassis_family,
            ops: tvAudit.profile.mmio_plan.length,
          })}
        </div>
      )}

      {tvTbcResult && (
        <Alert variant="success" data-testid="express-guided-tv-success" className="py-2">
          <CheckCircle2 className="h-4 w-4 text-emerald-400" />
          <AlertTitle className="text-xs">
            {t(cowSavedPath ? 'express.guidedSetup.tvTbcSuccessTitle' : 'express.guidedSetup.tvTbcPlanTitle')}
          </AlertTitle>
          <AlertDescription className="text-[11px] font-mono break-all">
            {cowSavedPath
              ? t('express.guidedSetup.tvTbcSuccessDesc', {
                  path: cowSavedPath,
                  sites: tvTbcResult.appliancePlan.verified_main_passthrough_sites.length,
                })
              : t('express.guidedSetup.tvTbcPlanDesc', {
                  sites: tvTbcResult.appliancePlan.verified_main_passthrough_sites.length,
                  steps: tvTbcResult.appliancePlan.steps.length,
                })}
          </AlertDescription>
        </Alert>
      )}
    </div>
  );
};
