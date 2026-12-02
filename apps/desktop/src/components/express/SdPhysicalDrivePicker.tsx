import React from 'react';
import { AlertTriangle } from 'lucide-react';
import {
  Alert,
  AlertDescription,
  AlertTitle,
  EmptyState,
  Input,
  Select,
} from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';
import type { SdTargetDriveInfo } from '@/models';
import { formatSdAdvisoryDetail, formatSdCardClassLabel } from './expressStageLabels';

export interface SdPhysicalDrivePickerProps {
  readonly sdTargets: readonly SdTargetDriveInfo[];
  readonly selectedDevicePath: string;
  readonly onSelectDevicePath: (path: string) => void;
  readonly selectedSdDrive: SdTargetDriveInfo | null;
  readonly sdConfirmToken: string;
  readonly onChangeConfirmToken: (token: string) => void;
}

export const SdPhysicalDrivePicker: React.FC<SdPhysicalDrivePickerProps> = ({
  sdTargets,
  selectedDevicePath,
  onSelectDevicePath,
  selectedSdDrive,
  sdConfirmToken,
  onChangeConfirmToken,
}) => {
  const { t } = useTranslation();
  if (sdTargets.length === 0) {
    return <EmptyState compact title={t('express.sdMission.noPhysicalSd')} />;
  }
  return (
    <div className="space-y-2 pt-1">
      <Select
        aria-label={t('express.sdMission.targetModePhysical')}
        data-testid="express-sd-drive-select"
        value={selectedDevicePath}
        onChange={e => onSelectDevicePath(e.target.value)}
      >
        {sdTargets.map(drive => (
          <option key={drive.device_path} value={drive.device_path}>
            {drive.display_name} ({drive.size_gb} GB • {formatSdCardClassLabel(drive.advisory.card_class, t)})
          </option>
        ))}
      </Select>
      {selectedSdDrive?.advisory.is_sdxc_warning && (
        <Alert variant="warning" className="py-2">
          <AlertTriangle className="h-4 w-4" />
          <AlertTitle>{t('express.sdMission.sdxcWarningTitle')}</AlertTitle>
          <AlertDescription className="text-[11px]">
            {formatSdAdvisoryDetail(selectedSdDrive.advisory.is_sdxc_warning, t)}
          </AlertDescription>
        </Alert>
      )}
      {selectedSdDrive && (
        <div className="space-y-1">
          <label htmlFor="express-sd-confirm" className="text-[11px] font-mono text-amber-300 block">
            {t('express.sdMission.confirmTokenLabel', {
              expected: selectedSdDrive.expected_confirm_token,
            })}
          </label>
          <Input
            id="express-sd-confirm"
            data-testid="express-sd-confirm-input"
            value={sdConfirmToken}
            onChange={e => onChangeConfirmToken(e.target.value)}
            placeholder={t('express.sdMission.confirmTokenPlaceholder')}
          />
        </div>
      )}
    </div>
  );
};
