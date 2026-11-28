import React from 'react';
import {
  AlertTriangle,
  CheckCircle2,
  HardDrive,
  RefreshCw,
} from 'lucide-react';
import { useTranslation } from '@/i18n/useTranslation';
import type { DriveRoleFilter, DriveWriteReport, PhysicalDriveInfo } from '@/models';
import {
  HddWriteConfirmationPanel,
  type HddWriteConfirmationPanelProps,
} from './HddWriteConfirmationPanel';
import { StorageDeviceSelector } from './StorageDeviceSelector';

export interface HddWriterCardProps extends Omit<HddWriteConfirmationPanelProps, 'selectedDrive'> {
  readonly drives: readonly PhysicalDriveInfo[];
  readonly filteredDrives: readonly PhysicalDriveInfo[];
  readonly roleFilter: DriveRoleFilter;
  readonly setRoleFilter: (filter: DriveRoleFilter) => void;
  readonly unmountingPath: string | null;
  readonly unmountDrive: (devicePath: string) => Promise<boolean>;
  readonly selectedDrive: PhysicalDriveInfo | null;
  readonly setSelectedDrive: (drive: PhysicalDriveInfo | null) => void;
  readonly loadingDrives: boolean;
  readonly writeReport: DriveWriteReport | null;
  readonly fetchDrives: () => Promise<void>;
}

export const HddWriterCard: React.FC<HddWriterCardProps> = ({
  filteredDrives,
  roleFilter,
  setRoleFilter,
  unmountingPath,
  unmountDrive,
  selectedDrive,
  setSelectedDrive,
  loadingDrives,
  confirmInput,
  setConfirmInput,
  customSizeGb,
  setCustomSizeGb,
  rawImagePath,
  setRawImagePath,
  resolvedTargetSectors,
  executing,
  writeReport,
  expectedToken,
  isTokenValid,
  fetchDrives,
  handleProceduralFormat,
  handleWriteRawImage,
  handleRestoreMirrors,
}) => {
  const { t } = useTranslation();

  return (
    <div className="rounded-xl bg-bench-900 border border-slate-800 p-6 shadow-xl space-y-6 font-mono">
      <div className="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4 border-b border-slate-800 pb-4">
        <div>
          <h3 className="text-sm font-bold text-slate-100 flex items-center gap-2">
            <HardDrive className="w-5 h-5 text-cyan-400" />
            <span>{t('hdd.writer.title')}</span>
          </h3>
          <p className="text-xs text-slate-400 mt-1">{t('hdd.writer.subtitle')}</p>
        </div>
        <button
          type="button"
          onClick={() => void fetchDrives()}
          disabled={loadingDrives}
          className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-750 text-slate-300 text-xs font-semibold flex items-center gap-1.5 transition-colors"
        >
          <RefreshCw className={`w-3.5 h-3.5 ${loadingDrives ? 'animate-spin' : ''}`} />
          <span>{t('hdd.writer.refreshBtn')}</span>
        </button>
      </div>

      <div className="p-4 rounded-xl bg-amber-950/30 border border-amber-800/60 text-xs space-y-2">
        <div className="flex items-center gap-2 text-amber-400 font-bold">
          <AlertTriangle className="w-4 h-4 shrink-0" />
          <span>{t('hdd.writer.safetyTitle')}</span>
        </div>
        <p className="text-slate-300 leading-relaxed text-[11px]">
          {t('hdd.writer.safetyBodyWindowsPrefix')}{' '}
          <code className="text-rose-400">\\.\PhysicalDrive0</code> {t('hdd.writer.safetyBodyMiddle')}{' '}
          <code className="text-rose-400">/dev/sda</code> {t('hdd.writer.safetyBodySuffix')}
        </p>
      </div>

      <div className="space-y-3">
        <span className="text-xs text-slate-400 font-semibold uppercase block">
          {t('hdd.writer.selectTargetLabel')}
        </span>
        <StorageDeviceSelector
          drives={filteredDrives}
          selectedDevicePath={selectedDrive?.device_path}
          roleFilter={roleFilter}
          onChangeRoleFilter={setRoleFilter}
          loading={loadingDrives}
          unmountingPath={unmountingPath}
          onRefresh={() => void fetchDrives()}
          onSelectDrive={(drive) => setSelectedDrive(drive)}
          onUnmountDrive={(path) => void unmountDrive(path)}
        />
      </div>

      {selectedDrive && selectedDrive.safe_to_write && (
        <HddWriteConfirmationPanel
          selectedDrive={selectedDrive}
          confirmInput={confirmInput}
          setConfirmInput={setConfirmInput}
          customSizeGb={customSizeGb}
          setCustomSizeGb={setCustomSizeGb}
          rawImagePath={rawImagePath}
          setRawImagePath={setRawImagePath}
          resolvedTargetSectors={resolvedTargetSectors}
          executing={executing}
          expectedToken={expectedToken}
          isTokenValid={isTokenValid}
          handleProceduralFormat={handleProceduralFormat}
          handleWriteRawImage={handleWriteRawImage}
          handleRestoreMirrors={handleRestoreMirrors}
        />
      )}

      {writeReport && (
        <div className="p-4 rounded-xl bg-emerald-500/10 border border-emerald-500/40 text-xs space-y-1">
          <div className="flex items-center gap-2 text-emerald-300 font-bold">
            <CheckCircle2 className="w-4 h-4" />
            <span>{t('hdd.writer.reportSuccessTitle', { op: writeReport.operation })}</span>
          </div>
          <p className="text-slate-300 text-[11px]">
            {t('hdd.writer.reportSuccessMeta', {
              msg: writeReport.message,
              bytes: writeReport.bytes_written.toLocaleString(),
              sectors: writeReport.sectors_written.toLocaleString(),
              device: writeReport.device_path,
            })}
          </p>
        </div>
      )}
    </div>
  );
};
