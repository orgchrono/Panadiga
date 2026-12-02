import React from 'react';
import { Cpu, Loader2, ShieldCheck, Usb } from 'lucide-react';
import {
  Alert,
  AlertDescription,
  AlertTitle,
  Button,
  Select,
} from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';
import type {
  DigaModelProfile,
  PicoUf2Variant,
  ResolvedModelProfile,
  SdLoaderProfile,
} from '@/models';
import { DigaModelSelect } from './DigaModelSelect';
import { ExpressModeChoiceGroup } from './ExpressModeChoiceGroup';

const ResolvedHardwareSummaryBox: React.FC<{
  readonly resolved: ResolvedModelProfile | null;
  readonly isLoading: boolean;
}> = ({ resolved, isLoading }) => {
  const { t } = useTranslation();
  if (!resolved) {
    return (
      <div className="text-xs text-slate-400">
        {isLoading ? t('express.vault.loadingSpec') : t('express.vault.noSpecYet')}
      </div>
    );
  }
  const flashPart = resolved.flashChip?.part_number ?? t('express.vault.unknownValue');
  const socLabel = resolved.soc?.part_number ?? resolved.socCore?.isa ?? t('express.vault.unknownValue');
  const nvramHex = resolved.nvramUncachedVaHex ?? t('express.vault.unknownValue');
  const iplRange = resolved.iplProtectedRangeHex ?? t('express.vault.unknownValue');
  const eepromList = resolved.eepromChips.map(e => e.part_number).join(', ') || t('express.vault.noneValue');
  const mediaList = resolved.mediaFormats.map(m => m.filesystem).join(', ') || t('express.vault.naValue');

  return (
    <details
      data-testid="express-vault-resolved-spec"
      className="rounded-lg border border-slate-800 bg-slate-900/70 p-2.5 text-[11px] font-mono text-slate-300"
    >
      <summary className="cursor-pointer select-none flex items-center gap-1.5 text-cyan-300">
        <Cpu className="w-3.5 h-3.5" />
        <span>{t('express.vault.resolvedSpecSummary')}</span>
      </summary>
      <div className="mt-2 space-y-1">
        <div className="flex items-center gap-1.5 text-cyan-300">
          <span>
            {flashPart} • {socLabel}
          </span>
        </div>
        <div>{t('express.vault.resolvedNvramIpl', { nvram: nvramHex, ipl: iplRange })}</div>
        <div>{t('express.vault.resolvedEepromMedia', { eeprom: eepromList, media: mediaList })}</div>
      </div>
    </details>
  );
};

export interface VaultStepProfileAndPicoGridProps {
  readonly modelCatalog: readonly DigaModelProfile[];
  readonly selectedModel: string;
  readonly onSelectModel: (model: string) => void;
  readonly loaderProfile: SdLoaderProfile;
  readonly onSelectLoaderProfile: (profile: SdLoaderProfile) => void;
  readonly resolvedProfile: ResolvedModelProfile | null;
  readonly isLoading: boolean;
  readonly sessionError: string | null;
  readonly sessionBusy: boolean;
  readonly onInitializeVaultSession: () => void;
  readonly uf2Variant: PicoUf2Variant;
  readonly onSelectUf2Variant: (variant: PicoUf2Variant) => void;
  readonly bootselDrives: readonly string[];
  readonly uf2Error: string | null;
  readonly uf2Busy: boolean;
  readonly uf2Report: { readonly message: string } | null;
  readonly onDetectBootsel: () => void;
  readonly onFlashPicoUf2: () => void;
}

export const VaultStepProfileAndPicoGrid: React.FC<VaultStepProfileAndPicoGridProps> = ({
  modelCatalog,
  selectedModel,
  onSelectModel,
  loaderProfile,
  onSelectLoaderProfile,
  resolvedProfile,
  isLoading,
  sessionError,
  sessionBusy,
  onInitializeVaultSession,
  uf2Variant,
  onSelectUf2Variant,
  bootselDrives,
  uf2Error,
  uf2Busy,
  uf2Report,
  onDetectBootsel,
  onFlashPicoUf2,
}) => {
  const { t } = useTranslation();

  return (
    <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
      <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-4 space-y-3">
        <h3 className="text-xs font-mono font-bold text-cyan-300">
          {t('express.vault.step1ProfileTitle')}
        </h3>
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
          <DigaModelSelect
            ariaLabel={t('express.sdMission.modelLabel')}
            testId="express-vault-model-select"
            modelCatalog={modelCatalog}
            value={selectedModel}
            onChange={onSelectModel}
          />
          <Select
            aria-label={t('express.vault.loaderProfileLabel')}
            data-testid="express-vault-loader-select"
            value={loaderProfile}
            onChange={e =>
              onSelectLoaderProfile(e.target.value === 'ver063' ? 'ver063' : ('ver061' satisfies SdLoaderProfile))
            }
          >
            <option value="ver061">{t('express.vault.loaderVer061')}</option>
            <option value="ver063">{t('express.vault.loaderVer063')}</option>
          </Select>
        </div>

        <ResolvedHardwareSummaryBox resolved={resolvedProfile} isLoading={isLoading} />

        {sessionError && (
          <Alert variant="destructive" className="py-2">
            <AlertDescription className="text-xs font-mono">{sessionError}</AlertDescription>
          </Alert>
        )}

        <Button
          type="button"
          variant="default"
          data-testid="express-vault-init-btn"
          disabled={sessionBusy}
          onClick={onInitializeVaultSession}
          className="w-full gap-2"
        >
          {sessionBusy ? <Loader2 className="w-4 h-4 animate-spin" /> : <ShieldCheck className="w-4 h-4" />}
          <span>{t('express.vault.initBtn')}</span>
        </Button>
      </div>

      <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-4 space-y-3">
        <h3 className="text-xs font-mono font-bold text-cyan-300">
          {t('express.vault.step3PicoTitle')}
        </h3>
        <p className="text-[11px] text-slate-400">{t('express.vault.step3PicoDesc')}</p>
        <ExpressModeChoiceGroup
          activeValue={uf2Variant}
          activeVariant="emerald"
          onSelect={onSelectUf2Variant}
          options={[
            { value: 'rp2040', label: t('express.vault.uf2Rp2040Label'), testId: 'express-vault-uf2-rp2040' },
            { value: 'rp2350', label: t('express.vault.uf2Rp2350Label'), testId: 'express-vault-uf2-rp2350' },
          ]}
        />
        <div className="text-[11px] font-mono text-slate-400">
          {t('express.vault.bootselLabel')}:{' '}
          {bootselDrives.length > 0 ? bootselDrives.join(', ') : t('express.vault.noBootsel')}
        </div>
        {uf2Error && (
          <Alert variant="destructive" className="py-2">
            <AlertDescription className="text-xs font-mono">{uf2Error}</AlertDescription>
          </Alert>
        )}
        <div className="flex gap-2">
          <Button type="button" variant="secondary" onClick={onDetectBootsel} className="flex-1">
            {t('express.vault.detectBootselBtn')}
          </Button>
          <Button
            type="button"
            variant="emerald"
            data-testid="express-vault-flash-uf2-btn"
            disabled={uf2Busy}
            onClick={onFlashPicoUf2}
            className="flex-1 gap-1"
          >
            {uf2Busy ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Usb className="w-3.5 h-3.5" />}
            <span>{t('express.vault.flashUf2Btn')}</span>
          </Button>
        </div>
        {uf2Report && (
          <Alert variant="success" className="py-2">
            <AlertTitle className="text-xs font-mono">{uf2Report.message}</AlertTitle>
          </Alert>
        )}
      </div>
    </div>
  );
};
