import React, { useState } from 'react';
import { Disc3, HardDriveDownload, Loader2 } from 'lucide-react';
import type {
  SdCardCreatorReport,
  SdUnbrickKitReport,
  SdUnbrickKitRequestDto,
} from '@/models';
import {
  Badge,
  Button,
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';
import { SdHardenSection } from './SdHardenSection';
import type { TbcSdPipelineVm } from './TbcLabAndSdHardenPipeline';
import {
  type BgoMode,
  buildSdKitRequestPayload,
  type HddCapacityTargetOption,
  type MainPassthroughMode,
  resolveHddCapacitySelection,
  resolveSdOverallBadgeVariant,
  type SdDiskVerificationProps,
  type SdLoaderProfile,
} from './unbrickDomain';
import { SdFat16ResultBanner } from './SdFat16ResultBanner';
import { SdKitPathInputs } from './SdKitPathInputs';
import { SdKitProfileControls } from './SdKitProfileControls';
import { SdVerificationPanel } from './SdVerificationPanel';

interface SdKitBuilderCardProps extends SdDiskVerificationProps {
  discoveredPanaDvd: string | null;
  discoveredSdDir: string | null;
  kitLoading: boolean;
  kitResult: SdUnbrickKitReport | null;
  kitError: string | null;
  onBuildKit: (request: SdUnbrickKitRequestDto) => Promise<SdUnbrickKitReport | null>;
  fat16Loading?: boolean;
  fat16Report?: SdCardCreatorReport | null;
  fat16Error?: string | null;
  onCreateFat16Image?: (params: {
    panaDvdPath?: string;
    includePanaSd?: boolean;
    loaderProfile?: SdLoaderProfile;
  }) => Promise<SdCardCreatorReport | null>;
  hardenVm?: TbcSdPipelineVm;
}

export const SdKitBuilderCard: React.FC<SdKitBuilderCardProps> = ({
  discoveredPanaDvd,
  discoveredSdDir,
  kitLoading,
  kitResult,
  kitError,
  verifyLoading,
  verifyResult,
  verifyError,
  onBuildKit,
  onVerifyMedia,
  diskLoading = false,
  diskResult = null,
  diskError = null,
  onInspectSdDisk,
  sdDrives,
  sdDriveFilter,
  onChangeSdDriveFilter,
  sdDrivesLoading,
  onRefreshSdDrives,
  autoSdDiskTarget,
  autoSdMountDir,
  fat16Loading = false,
  fat16Report = null,
  fat16Error = null,
  onCreateFat16Image,
  hardenVm,
}) => {
  const { t } = useTranslation();
  const [outputDir, setOutputDir] = useState('firmware_and_images/sd_unbrick_kit');
  const [editedPanaDvd, setEditedPanaDvd] = useState<string | null>(null);
  const [editedVerifyDir, setEditedVerifyDir] = useState<string | null>(null);
  const panaDvdPath = editedPanaDvd ?? discoveredPanaDvd ?? 'firmware_and_images/PANA_DVD.FRM';
  const verifyDir =
    editedVerifyDir ?? discoveredSdDir ?? 'firmware_and_images/sd_unbrick_kit';
  const [mainPath, setMainPath] = useState('');
  const [loaderProfile, setLoaderProfile] = useState<SdLoaderProfile>('ver061');
  const [bgoMode, setBgoMode] = useState<BgoMode>('bypass');
  const [mainMode, setMainMode] = useState<MainPassthroughMode>('av_passthrough');
  const [includePanaSd, setIncludePanaSd] = useState(true);
  const [unlockHddDynamic, setUnlockHddDynamic] = useState(true);
  const [hddCapacityTarget, setHddCapacityTarget] = useState<HddCapacityTargetOption>('dynamic');

  const [outDirError, setOutDirError] = useState<string | null>(null);
  const [success, setSuccess] = useState<string | null>(null);

  const handleBuildSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const capacitySelection = resolveHddCapacitySelection(hddCapacityTarget);
    const { errorKey, request } = buildSdKitRequestPayload({
      outputDir,
      panaDvdPath,
      mainPath,
      bgoMode,
      mainMode,
      loaderProfile,
      includePanaSd,
      unlockHddDynamic: capacitySelection.unlockHddDynamic,
      hddTargetGb: capacitySelection.hddTargetGb,
    });
    if (errorKey || !request) {
      setOutDirError(errorKey ? t(errorKey) : null);
      return;
    }
    setOutDirError(null);
    setSuccess(null);
    const built = await onBuildKit(request);
    if (built) {
      setEditedVerifyDir(built.output_dir);
      setSuccess(`${t('unbrick.sdKit.successTitle')}: ${built.digadiag_path}`);
    }
  };

  return (
    <Card className="h-full flex flex-col">
      <CardHeader>
        <div className="flex items-start justify-between gap-2">
          <div>
            <CardTitle className="flex items-center gap-2">
              <HardDriveDownload className="w-4 h-4 text-emerald-400" />
              <span>{t('unbrick.sdKit.title')}</span>
            </CardTitle>
            <CardDescription className="mt-1">{t('unbrick.sdKit.desc')}</CardDescription>
          </div>
          <Badge variant={resolveSdOverallBadgeVariant(verifyResult?.overall_status)}>
            {verifyResult?.overall_status ?? t('dashboard.binaries.statusReady')}
          </Badge>
        </div>
      </CardHeader>

      <CardContent className="space-y-4 flex-1">
        <form onSubmit={handleBuildSubmit} className="space-y-3 text-xs" noValidate>
          <SdKitPathInputs
            outputDir={outputDir}
            outDirError={outDirError}
            onChangeOutputDir={val => {
              setOutputDir(val);
              hardenVm?.setSdOutputDir(val);
              if (outDirError) setOutDirError(null);
            }}
            panaDvdPath={panaDvdPath}
            onChangePanaDvdPath={val => {
              setEditedPanaDvd(val);
              hardenVm?.setPanaDvdPath(val);
            }}
            mainPath={mainPath}
            onChangeMainPath={setMainPath}
          />

          <SdKitProfileControls
            bgoMode={bgoMode}
            onChangeBgoMode={setBgoMode}
            mainMode={mainMode}
            onChangeMainMode={setMainMode}
            loaderProfile={loaderProfile}
            onChangeLoaderProfile={setLoaderProfile}
            includePanaSd={includePanaSd}
            onChangeIncludePanaSd={setIncludePanaSd}
            unlockHddDynamic={unlockHddDynamic}
            onChangeUnlockHddDynamic={setUnlockHddDynamic}
            hddCapacityTarget={hddCapacityTarget}
            onChangeHddCapacityTarget={setHddCapacityTarget}
          />

          <div className="flex flex-wrap items-center gap-2">
            <Button
              type="submit"
              data-testid="sd-kit-submit-btn"
              variant="emerald"
              size="sm"
              disabled={kitLoading}
              className="w-full sm:w-auto"
            >
              {kitLoading ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin mr-1.5" />
              ) : (
                <Disc3 className="w-3.5 h-3.5 mr-1.5" />
              )}
              <span>{kitLoading ? t('unbrick.sdKit.building') : t('unbrick.sdKit.submit')}</span>
            </Button>

            {onCreateFat16Image && (
              <Button
                type="button"
                data-testid="unbrick-sd-fat16-img-btn"
                variant="outline"
                size="sm"
                disabled={fat16Loading}
                onClick={() =>
                  void onCreateFat16Image({
                    panaDvdPath,
                    includePanaSd,
                    loaderProfile,
                  })
                }
                className="gap-1.5 border-cyan-500/40 text-cyan-200"
              >
                {fat16Loading ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                ) : (
                  <HardDriveDownload className="w-3.5 h-3.5" />
                )}
                <span>{t('express.sdMission.createBtn')}</span>
              </Button>
            )}
          </div>
        </form>

        <SdFat16ResultBanner
          fat16Error={fat16Error}
          fat16Report={fat16Report}
          kitError={kitError}
          kitResult={kitResult}
          kitSuccess={success}
        />

        <SdVerificationPanel
          verifyDir={verifyDir}
          onChangeVerifyDir={setEditedVerifyDir}
          verifyLoading={verifyLoading}
          verifyResult={verifyResult}
          verifyError={verifyError}
          onVerifyMedia={onVerifyMedia}
          diskLoading={diskLoading}
          diskResult={diskResult}
          diskError={diskError}
          onInspectSdDisk={onInspectSdDisk}
          sdDrives={sdDrives}
          sdDriveFilter={sdDriveFilter}
          onChangeSdDriveFilter={onChangeSdDriveFilter}
          sdDrivesLoading={sdDrivesLoading}
          onRefreshSdDrives={onRefreshSdDrives}
          autoSdDiskTarget={autoSdDiskTarget}
          autoSdMountDir={autoSdMountDir}
        />

        {hardenVm && <SdHardenSection {...hardenVm} hideSharedInputs />}
      </CardContent>
    </Card>
  );
};
