import React from 'react';
import { Select } from '@/components/ui';
import { MIB_BYTES } from '@/constants/hardwareSpecs';
import type { DigaModelProfile } from '@/models';
import {
  DIGAOS_CONFIG,
  DIGAOS_DEVICE_CATALOG,
} from '@/models/generated/digaos';
import {
  SSOT_DEFAULT_MODEL_ID,
  SSOT_MODEL_PROJECTIONS,
} from '@/models/generated/ssot';

const resolveCatalogMeta = (
  modelId: string,
): { readonly series: string; readonly socName: string } => {
  const model = DIGAOS_DEVICE_CATALOG.models.find(m => m.model_id === modelId);
  if (!model) {
    return { series: 'UNKNOWN', socName: 'UNKNOWN' };
  }
  const board =
    model.board_idx < DIGAOS_DEVICE_CATALOG.boards.length
      ? DIGAOS_DEVICE_CATALOG.boards[model.board_idx]
      : undefined;
  const soc = board ? DIGAOS_DEVICE_CATALOG.socs.find(s => s.id === board.soc_id) : undefined;
  const target = soc
    ? DIGAOS_CONFIG.soc_targets.find(t => t.soc_core_id === soc.core_ref)
    : undefined;
  const socName =
    target && soc
      ? `${target.isa} (${soc.part_number})`
      : target
        ? target.isa
        : soc
          ? soc.part_number
          : 'UNKNOWN';
  return { series: model.series, socName };
};

const WITH_SECTOR_BANKS = SSOT_MODEL_PROJECTIONS.filter(p => p.sectorBanks.length > 0);
const FALLBACK_MODELS: readonly DigaModelProfile[] = [
  ...WITH_SECTOR_BANKS.filter(p => p.modelId === SSOT_DEFAULT_MODEL_ID),
  ...WITH_SECTOR_BANKS.filter(p => p.modelId !== SSOT_DEFAULT_MODEL_ID),
].map(p => {
  const totalBytes = p.sectorBanks.reduce((sum, b) => sum + b.count * b.sectorSizeBytes, 0);
  const meta = resolveCatalogMeta(p.modelId);
  return {
    model_id: p.modelId,
    series: meta.series,
    flash_size_mb: totalBytes / MIB_BYTES,
    flash_size_bytes: totalBytes,
    nvram_base_hex: p.nvramUncachedVaHex ?? 'UNKNOWN',
    sector_geometry: p.derivedSectorGeometry ?? '',
    soc_name: meta.socName,
  };
});

export interface DigaModelSelectProps {
  readonly id?: string;
  readonly ariaLabel?: string;
  readonly testId: string;
  readonly modelCatalog: readonly DigaModelProfile[];
  readonly value: string;
  readonly onChange: (modelId: string) => void;
}

export const DigaModelSelect: React.FC<DigaModelSelectProps> = ({
  id,
  ariaLabel,
  testId,
  modelCatalog,
  value,
  onChange,
}) => {
  const models = modelCatalog.length > 0 ? modelCatalog : FALLBACK_MODELS;
  return (
    <Select
      id={id}
      aria-label={ariaLabel}
      data-testid={testId}
      value={value}
      onChange={e => onChange(e.target.value)}
    >
      {models.length === 0 ? (
        <option value="">—</option>
      ) : (
        models.map(item => (
          <option key={item.model_id} value={item.model_id}>
            {item.model_id} ({item.flash_size_mb} MB)
          </option>
        ))
      )}
    </Select>
  );
};
