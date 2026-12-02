import React from 'react';
import { CheckCircle2, Cpu, Loader2, Wrench } from 'lucide-react';
import {
  Alert,
  AlertDescription,
  AlertTitle,
  Badge,
  Button,
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from '@/components/ui';
import { SPANSION_BGO_SECTOR_RANGE_LABEL } from '@/constants';
import { useTranslation } from '@/i18n/useTranslation';
import type {
  Eh55BgoAuditReport,
  NorDumpProgressEvent,
  NorRepairExpressOutcome,
  NvramCleanReport,
  PicoEh55NorDumpResponse,
} from '@/models';
import { NorSourceStepCard } from './NorSourceStepCard';
import { NorThreeZoneHealthCard } from './NorThreeZoneHealthCard';
import { TechnicalDetailsDrawer, type TechnicalDetailRow } from './TechnicalDetailsDrawer';

export interface NorDumpPatchMissionProps {
  readonly norSourceMode: 'local' | 'pico';
  readonly onSelectSourceMode: (mode: 'local' | 'pico') => void;
  readonly localNorPath?: string;
  readonly onChangeLocalNorPath?: (path: string) => void;
  readonly picoPorts?: readonly string[];
  readonly picoPortsLoading?: boolean;
  readonly picoPortInput?: string;
  readonly onChangePortInput?: (port: string) => void;
  readonly onRefreshPorts?: () => void;
  readonly norCapturing: boolean;
  readonly norProgress: NorDumpProgressEvent | null;
  readonly norDumpReport: PicoEh55NorDumpResponse | null;
  readonly norAuditing: boolean;
  readonly norAuditNvram: NvramCleanReport | null;
  readonly norAuditBgo: Eh55BgoAuditReport | null;
  readonly norPatching: boolean;
  readonly norRepairResult: NorRepairExpressOutcome | null;
  readonly norError: string | null;
  readonly onExecuteInspect: () => void;
  readonly onExecuteSafeRepair: (liveUpperNor?: boolean) => void;
  readonly onOpenEngineering: () => void;
}

function buildNorTechRows(
  t: ReturnType<typeof useTranslation>['t'],
  norDumpReport: PicoEh55NorDumpResponse | null,
  norAuditNvram: NvramCleanReport | null,
  norRepairResult: NorRepairExpressOutcome | null,
): readonly TechnicalDetailRow[] {
  const dumpRows = norDumpReport
    ? [
        { label: t('express.technical.backupLabel'), value: norDumpReport.outputPath },
        { label: t('express.technical.sha256Label'), value: norDumpReport.sha256 },
      ]
    : [];
  const nvramRows = norAuditNvram
    ? [
        {
          label: t('express.technical.geometryLabel'),
          value: `SA0..SA10 (E05 RO) • ${SPANSION_BGO_SECTOR_RANGE_LABEL} (BGO FTL) • SA134..SA141 @ 0x${norAuditNvram.nvram_offset_start.toString(16).toUpperCase()}..0x${norAuditNvram.nvram_offset_end.toString(16).toUpperCase()}`,
        },
      ]
    : [];
  const repairRows = norRepairResult
    ? [
        { label: t('express.norMission.cowOutputLabel'), value: norRepairResult.summaryPath },
        {
          label: `${t('express.technical.sha256Label')} (${t('express.norMission.postSuffix')})`,
          value: norRepairResult.sha256,
        },
      ]
    : [];
  return [...dumpRows, ...nvramRows, ...repairRows];
}

export const NorDumpPatchMission: React.FC<NorDumpPatchMissionProps> = ({
  norSourceMode,
  onSelectSourceMode,
  localNorPath = '',
  onChangeLocalNorPath,
  picoPorts = [],
  picoPortsLoading = false,
  picoPortInput = '',
  onChangePortInput,
  onRefreshPorts,
  norCapturing,
  norProgress,
  norDumpReport,
  norAuditing,
  norAuditNvram,
  norAuditBgo,
  norPatching,
  norRepairResult,
  norError,
  onExecuteInspect,
  onExecuteSafeRepair,
  onOpenEngineering,
}) => {
  const { t } = useTranslation();
  const isInspecting = norCapturing || norAuditing;
  const hasAudit = Boolean(norAuditNvram || norAuditBgo);
  const techRows = buildNorTechRows(t, norDumpReport, norAuditNvram, norRepairResult);
  const inspectLabel = isInspecting
    ? t('express.norMission.inspectingBtn')
    : norSourceMode === 'pico'
      ? t('express.norMission.captureInspectBtn')
      : t('express.norMission.inspectBtn');

  return (
    <Card data-testid="express-mission-nor" className="border-slate-800 bg-bench-900/90 shadow-xl">
      <CardHeader>
        <div className="flex flex-wrap items-start justify-between gap-2">
          <div>
            <CardTitle className="flex items-center gap-2 text-base text-slate-100">
              <Cpu className="w-5 h-5 text-cyan-400" />
              <span>{t('express.norMission.title')}</span>
            </CardTitle>
            <CardDescription className="mt-1">{t('express.norMission.desc')}</CardDescription>
          </div>
          <Badge variant="outline" className="font-mono text-[10px] border-amber-500/40 text-amber-300">
            {t('express.norMission.badgeCow')}
          </Badge>
        </div>
      </CardHeader>

      <CardContent className="space-y-5">
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
          <NorSourceStepCard
            norSourceMode={norSourceMode}
            onSelectSourceMode={onSelectSourceMode}
            localNorPath={localNorPath}
            onChangeLocalNorPath={onChangeLocalNorPath}
            picoPorts={picoPorts}
            picoPortsLoading={picoPortsLoading}
            picoPortInput={picoPortInput}
            onChangePortInput={onChangePortInput}
            onRefreshPorts={onRefreshPorts}
            isInspecting={isInspecting}
            inspectLabel={inspectLabel}
            norProgress={norProgress}
            onExecuteInspect={onExecuteInspect}
          />

          <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-4 space-y-2.5">
            <h3 className="text-xs font-mono font-bold text-cyan-300">
              {t('express.norMission.step2Title')}
            </h3>
            <NorThreeZoneHealthCard hasAudit={hasAudit} norAuditNvram={norAuditNvram} norAuditBgo={norAuditBgo} />
          </div>

          <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-4 flex flex-col justify-between gap-3">
            <div className="space-y-2">
              <h3 className="text-xs font-mono font-bold text-cyan-300">
                {t('express.norMission.step3Title')}
              </h3>
              {norError && (
                <Alert variant="destructive" className="py-2">
                  <AlertDescription className="text-xs font-mono">{norError}</AlertDescription>
                </Alert>
              )}
              {norRepairResult && (
                <Alert variant="success" data-testid="express-nor-success" className="py-2">
                  <CheckCircle2 className="h-4 w-4 text-emerald-400" />
                  <AlertTitle>{t('express.norMission.successTitle')}</AlertTitle>
                  <AlertDescription className="text-[11px] font-mono break-all">
                    {norRepairResult.summaryPath}
                  </AlertDescription>
                </Alert>
              )}
            </div>

            <Button
              type="button"
              variant="emerald"
              data-testid="express-nor-repair-btn"
              disabled={norPatching || !hasAudit}
              onClick={() => onExecuteSafeRepair(false)}
              className="w-full gap-2"
            >
              {norPatching ? <Loader2 className="w-4 h-4 animate-spin" /> : <Wrench className="w-4 h-4" />}
              <span>{norPatching ? t('express.norMission.repairingBtn') : t('express.norMission.repairBtn')}</span>
            </Button>
          </div>
        </div>

        <TechnicalDetailsDrawer rows={techRows} onOpenEngineering={onOpenEngineering} testIdPrefix="express-nor-tech" />
      </CardContent>
    </Card>
  );
};
