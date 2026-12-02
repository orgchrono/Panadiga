import { useCallback, useMemo, useState } from 'react';
import {
  DECIMAL_GB_BYTES,
  HDD_DEFAULT_250GB_SECTORS,
  HDD_MIN_CAPACITY_GB,
  LBA_SECTOR_SIZE_BYTES,
} from '@/constants';
import { useToast } from '@/context/ToastContext';
import { translate } from '@/i18n/useTranslation';
import type { DriveWriteReport, PhysicalDriveInfo } from '@/models';
import { mintCanonicalOperationNonce } from '@/services/benchStreamService';
import { executeDiskWriteCommand } from '@/services/storageCryptoService';
import { useStorageDrives } from './useStorageDrives';

type HddWriteCommand = 'format_hdd_meihdfs' | 'write_hdd_image' | 'restore_hdd_mirrors';

type HddErrorKey =
  | 'errors.hdd.formatTokenSuffix'
  | 'errors.hdd.formatSuccess'
  | 'errors.hdd.formatError'
  | 'errors.hdd.writeTokenSuffix'
  | 'errors.hdd.writeSuccess'
  | 'errors.hdd.writeError'
  | 'errors.hdd.mirrorTokenSuffix'
  | 'errors.hdd.mirrorSuccess'
  | 'errors.hdd.mirrorError';

interface HddOperationDescriptor {
  readonly cmd: HddWriteCommand;
  readonly invalidTokenSuffixKey: HddErrorKey;
  readonly successTitleKey: HddErrorKey;
  readonly errorTitleKey: HddErrorKey;
  readonly buildArgs?: (
    drive: PhysicalDriveInfo,
    customSizeGb: number | null,
    rawImagePath: string,
  ) => Record<string, unknown>;
}

function resolveTargetSectors(
  selectedDrive: PhysicalDriveInfo | null,
  customSizeGb: number | null,
): number {
  if (customSizeGb !== null && customSizeGb >= HDD_MIN_CAPACITY_GB) {
    return Math.floor((customSizeGb * DECIMAL_GB_BYTES) / LBA_SECTOR_SIZE_BYTES);
  }
  if (selectedDrive && selectedDrive.size_bytes > 0) {
    return Math.floor(selectedDrive.size_bytes / LBA_SECTOR_SIZE_BYTES);
  }
  return HDD_DEFAULT_250GB_SECTORS;
}

const HDD_OPERATION_DESCRIPTORS: Readonly<Record<HddWriteCommand, HddOperationDescriptor>> =
  Object.freeze({
    format_hdd_meihdfs: {
      cmd: 'format_hdd_meihdfs',
      invalidTokenSuffixKey: 'errors.hdd.formatTokenSuffix',
      successTitleKey: 'errors.hdd.formatSuccess',
      errorTitleKey: 'errors.hdd.formatError',
      buildArgs: (drive, customSizeGb) => ({
        totalSectors: resolveTargetSectors(drive, customSizeGb),
      }),
    },
    write_hdd_image: {
      cmd: 'write_hdd_image',
      invalidTokenSuffixKey: 'errors.hdd.writeTokenSuffix',
      successTitleKey: 'errors.hdd.writeSuccess',
      errorTitleKey: 'errors.hdd.writeError',
      buildArgs: (_drive, _customSizeGb, rawImagePath) => ({
        imagePath: rawImagePath.trim() || undefined,
      }),
    },
    restore_hdd_mirrors: {
      cmd: 'restore_hdd_mirrors',
      invalidTokenSuffixKey: 'errors.hdd.mirrorTokenSuffix',
      successTitleKey: 'errors.hdd.mirrorSuccess',
      errorTitleKey: 'errors.hdd.mirrorError',
    },
  });

/**
 * Pure helper computing the required confirmation token for a physical disk target.
 */
export function getExpectedDriveConfirmToken(devicePath: string): string {
  return `CONFIRM-${devicePath.replace(/^\\\\.\\/, '')}`;
}

/**
 * Single Responsibility ViewModel: manages physical ATA/IDE disk enumeration and guarded
 * MEIHDFS write operations (format, raw image write, mirror recovery) via domain services.
 */
export function useHddWriterViewModel() {
  const { showToast } = useToast();
  const {
    drives,
    filteredDrives,
    roleFilter,
    setRoleFilter,
    loading: loadingDrives,
    unmountingPath,
    refresh: refreshDrives,
    unmountDrive,
  } = useStorageDrives('all', true);
  const [manualSelectedPath, setManualSelectedPath] = useState<string | null>(null);
  const [confirmInput, setConfirmInput] = useState<string>('');
  const [customSizeGb, setCustomSizeGb] = useState<number | null>(null);
  const [rawImagePath, setRawImagePath] = useState<string>('');
  const [executing, setExecuting] = useState<boolean>(false);
  const [writeReport, setWriteReport] = useState<DriveWriteReport | null>(null);

  const selectedDrive = useMemo<PhysicalDriveInfo | null>(() => {
    if (drives.length === 0) return null;
    if (manualSelectedPath) {
      const explicit = drives.find((d) => d.device_path === manualSelectedPath);
      if (explicit) return explicit;
    }
    return (
      drives.find((d) => d.safe_to_write && d.drive_role !== 'sd_card') ??
      drives.find((d) => d.safe_to_write) ??
      null
    );
  }, [drives, manualSelectedPath]);

  const setSelectedDrive = useCallback((drive: PhysicalDriveInfo | null) => {
    setManualSelectedPath(drive?.device_path ?? null);
  }, []);

  const fetchDrives = useCallback(async () => {
    await refreshDrives();
  }, [refreshDrives]);

  const runConfirmedOperation = useCallback(
    async (command: HddWriteCommand) => {
      if (!selectedDrive) return;
      const descriptor = HDD_OPERATION_DESCRIPTORS[command];
      const expected = getExpectedDriveConfirmToken(selectedDrive.device_path);
      const provided = confirmInput.trim();

      if (provided !== expected) {
        showToast({
          type: 'error',
          title: translate('errors.hdd.invalidConfirmToken'),
          message: translate('errors.hdd.tokenPromptMsg', {
            token: expected,
            suffix: translate(descriptor.invalidTokenSuffixKey),
          }),
        });
        return;
      }

      setExecuting(true);
      try {
        const extraArgs = descriptor.buildArgs
          ? descriptor.buildArgs(selectedDrive, customSizeGb, rawImagePath)
          : {};
        const targetDev = selectedDrive.device_path.trim();
        const domain =
          descriptor.cmd === 'format_hdd_meihdfs'
            ? 'hdd_format_meihdfs'
            : descriptor.cmd === 'write_hdd_image'
              ? 'hdd_write_image'
              : 'hdd_restore_mirrors';
        const payload =
          descriptor.cmd === 'format_hdd_meihdfs'
            ? String(extraArgs.totalSectors ?? 0)
            : descriptor.cmd === 'write_hdd_image'
              ? (typeof extraArgs.imagePath === 'string' && extraArgs.imagePath.trim()) ||
                'default_hdd_image'
              : targetDev;
        const nonceId = await mintCanonicalOperationNonce('nor_write', targetDev, domain, payload);
        const res = await executeDiskWriteCommand(
          descriptor.cmd,
          {
            devicePath: selectedDrive.device_path,
            confirmationToken: provided,
            ...extraArgs,
          },
          nonceId,
        );
        setWriteReport(res);
        showToast({
          type: 'success',
          title: translate(descriptor.successTitleKey),
          message: res.message,
        });
      } catch (err) {
        showToast({
          type: 'error',
          title: translate(descriptor.errorTitleKey),
          message: err instanceof Error ? err.message : String(err),
        });
      } finally {
        setExecuting(false);
      }
    },
    [selectedDrive, confirmInput, customSizeGb, rawImagePath, showToast],
  );

  const handleProceduralFormat = useCallback(
    () => runConfirmedOperation('format_hdd_meihdfs'),
    [runConfirmedOperation],
  );

  const handleWriteRawImage = useCallback(
    () => runConfirmedOperation('write_hdd_image'),
    [runConfirmedOperation],
  );

  const handleRestoreMirrors = useCallback(
    () => runConfirmedOperation('restore_hdd_mirrors'),
    [runConfirmedOperation],
  );

  const expectedToken = selectedDrive ? getExpectedDriveConfirmToken(selectedDrive.device_path) : '';
  const isTokenValid = Boolean(
    selectedDrive && selectedDrive.safe_to_write && confirmInput.trim() === expectedToken,
  );
  const resolvedTargetSectors = resolveTargetSectors(selectedDrive, customSizeGb);

  return {
    drives,
    filteredDrives,
    roleFilter,
    setRoleFilter,
    unmountingPath,
    unmountDrive,
    selectedDrive,
    setSelectedDrive,
    isLoading: loadingDrives || executing,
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
  };
}
