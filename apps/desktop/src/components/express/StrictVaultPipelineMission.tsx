import React from 'react';
import { FolderArchive } from 'lucide-react';
import {
  Badge,
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';
import type { DigaModelProfile, StrictVaultMissionState } from '@/models';
import { VaultDvdCreatorCard } from './VaultDvdCreatorCard';
import { VaultPreWriteGateCard } from './VaultPreWriteGateCard';
import { VaultSegregatedBucketsCard } from './VaultSegregatedBucketsCard';
import { VaultStepProfileAndPicoGrid } from './VaultStepProfileAndPicoGrid';

export interface StrictVaultPipelineMissionProps {
  readonly modelCatalog: readonly DigaModelProfile[];
  readonly selectedModel: string;
  readonly onSelectModel: (model: string) => void;
  readonly vm: StrictVaultMissionState;
}

export const StrictVaultPipelineMission: React.FC<StrictVaultPipelineMissionProps> = ({
  modelCatalog,
  selectedModel,
  onSelectModel,
  vm,
}) => {
  const { t } = useTranslation();

  return (
    <Card data-testid="express-mission-vault" className="border-slate-800 bg-bench-900/90 shadow-xl">
      <CardHeader>
        <div className="flex flex-wrap items-start justify-between gap-2">
          <div>
            <CardTitle className="flex items-center gap-2 text-base text-slate-100">
              <FolderArchive className="w-5 h-5 text-cyan-400" />
              <span>{t('express.vault.title')}</span>
            </CardTitle>
            <CardDescription className="mt-1">{t('express.vault.desc')}</CardDescription>
          </div>
          <Badge variant="success" className="font-mono text-[10px]">
            {t('express.vault.badgeZeroBlobs')}
          </Badge>
        </div>
      </CardHeader>

      <CardContent className="space-y-5">
        <VaultStepProfileAndPicoGrid
          modelCatalog={modelCatalog}
          selectedModel={selectedModel}
          onSelectModel={onSelectModel}
          loaderProfile={vm.loaderProfile}
          onSelectLoaderProfile={vm.setLoaderProfile}
          resolvedProfile={vm.resolvedProfile}
          isLoading={vm.isLoading}
          sessionError={vm.sessionError}
          sessionBusy={vm.sessionBusy}
          onInitializeVaultSession={() => void vm.initializeVaultSession()}
          uf2Variant={vm.uf2Variant}
          onSelectUf2Variant={vm.setUf2Variant}
          bootselDrives={vm.bootselDrives}
          uf2Error={vm.uf2Error}
          uf2Busy={vm.uf2Busy}
          uf2Report={vm.uf2Report}
          onDetectBootsel={() => void vm.detectBootsel()}
          onFlashPicoUf2={() => void vm.flashPicoUf2()}
        />

        <VaultSegregatedBucketsCard
          activeSession={vm.activeSession}
          ingestPathInput={vm.ingestPathInput}
          onChangeIngestPathInput={vm.setIngestPathInput}
          ingestBucketOverride={vm.ingestBucketOverride}
          onChangeIngestBucketOverride={vm.setIngestBucketOverride}
          ingestBusy={vm.ingestBusy}
          ingestError={vm.ingestError}
          onIngestIntoVault={() => void vm.ingestIntoVault()}
        />

        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          <VaultDvdCreatorCard
            opticalBurners={vm.opticalBurners}
            dvdTargetMode={vm.dvdTargetMode}
            onSelectDvdTargetMode={vm.setDvdTargetMode}
            selectedBurnerId={vm.selectedBurnerId}
            onSelectBurnerId={vm.setSelectedBurnerId}
            dvdConfirmToken={vm.dvdConfirmToken}
            onChangeDvdConfirmToken={vm.setDvdConfirmToken}
            dvdBusy={vm.dvdBusy}
            dvdProgress={vm.dvdProgress}
            dvdReport={vm.dvdReport}
            dvdError={vm.dvdError}
            onRefreshBurners={() => void vm.refreshBurners()}
            onExecuteDvdCreate={() => void vm.executeDvdCreate()}
          />
          <VaultPreWriteGateCard
            emuGateBusy={vm.emuGateBusy}
            emuGateReport={vm.emuGateReport}
            emuGateError={vm.emuGateError}
            onExecuteMandatoryEmuGate={() => void vm.executeMandatoryEmuGate()}
            hddTargets={vm.hddTargets}
            hddDevicePath={vm.hddDevicePath}
            onChangeHddDevicePath={vm.setHddDevicePath}
            hddConfirmToken={vm.hddConfirmToken}
            onChangeHddConfirmToken={vm.setHddConfirmToken}
            hddBusy={vm.hddBusy}
            hddReport={vm.hddReport}
            hddError={vm.hddError}
            onExecuteComposedHddFlash={() => void vm.executeComposedHddFlash()}
          />
        </div>
      </CardContent>
    </Card>
  );
};
