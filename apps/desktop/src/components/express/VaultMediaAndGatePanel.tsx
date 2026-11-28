import React from 'react';
import { VaultDvdCreatorCard, type VaultDvdCreatorCardProps } from './VaultDvdCreatorCard';
import { VaultPreWriteGateCard, type VaultPreWriteGateCardProps } from './VaultPreWriteGateCard';

export type VaultMediaAndGatePanelProps = VaultDvdCreatorCardProps & VaultPreWriteGateCardProps;

export const VaultMediaAndGatePanel: React.FC<VaultMediaAndGatePanelProps> = props => (
  <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
    <VaultDvdCreatorCard {...props} />
    <VaultPreWriteGateCard {...props} />
  </div>
);
