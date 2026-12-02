import React from 'react';
import { Input } from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';

export interface SdKitPathInputsProps {
  readonly outputDir: string;
  readonly outDirError: string | null;
  readonly onChangeOutputDir: (val: string) => void;
  readonly panaDvdPath: string;
  readonly onChangePanaDvdPath: (val: string) => void;
  readonly mainPath: string;
  readonly onChangeMainPath: (val: string) => void;
}

export const SdKitPathInputs: React.FC<SdKitPathInputsProps> = ({
  outputDir,
  outDirError,
  onChangeOutputDir,
  panaDvdPath,
  onChangePanaDvdPath,
  mainPath,
  onChangeMainPath,
}) => {
  const { t } = useTranslation();

  return (
    <>
      <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
        <div className="space-y-1">
          <label htmlFor="sd-kit-outdir" className="text-slate-400 block font-mono">
            {t('unbrick.sdKit.outputDir')}
          </label>
          <Input
            id="sd-kit-outdir"
            value={outputDir}
            aria-invalid={Boolean(outDirError)}
            aria-describedby={outDirError ? 'sd-kit-outdir-err' : undefined}
            onChange={e => onChangeOutputDir(e.target.value)}
            placeholder={t('unbrick.sdKit.outputDirPlaceholder')}
          />
          {outDirError && (
            <p id="sd-kit-outdir-err" className="text-[11px] text-rose-400 font-mono">
              {outDirError}
            </p>
          )}
        </div>

        <div className="space-y-1">
          <label htmlFor="sd-kit-pana-dvd" className="text-slate-400 block font-mono">
            {t('unbrick.sdKit.sourceFrm')}
          </label>
          <Input
            id="sd-kit-pana-dvd"
            value={panaDvdPath}
            onChange={e => onChangePanaDvdPath(e.target.value)}
            placeholder={t('unbrick.sdKit.sourceFrmPlaceholder')}
          />
        </div>
      </div>

      <div className="space-y-1">
        <label htmlFor="sd-kit-main-path" className="text-slate-400 block font-mono">
          {t('unbrick.sdKit.mainPath')}
        </label>
        <Input
          id="sd-kit-main-path"
          data-testid="sd-kit-main-path"
          value={mainPath}
          onChange={e => onChangeMainPath(e.target.value)}
          placeholder={t('unbrick.sdKit.mainPathPlaceholder')}
        />
      </div>
    </>
  );
};
