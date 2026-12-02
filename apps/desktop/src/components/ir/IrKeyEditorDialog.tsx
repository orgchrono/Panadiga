import React, { useState } from 'react';
import { Trash2 } from 'lucide-react';
import {
  Alert,
  AlertDescription,
  Button,
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui';
import {
  KASEIKYO_HEADER_BYTE0,
  KASEIKYO_HEADER_BYTE1,
  MAX_BYTE_VALUE,
} from '@/constants';
import { useTranslation } from '@/i18n/useTranslation';
import type { DynamicRemoteKey, KeyProtocol, KeySection, KeyTone } from '@/models/ir';
import { IrKeyEditorFields } from './IrKeyEditorFields';

interface IrKeyEditorDialogProps {
  keyItem: DynamicRemoteKey | null;
  onClose: () => void;
  onSave: (updated: DynamicRemoteKey) => void;
  onDelete: (keyId: string) => void;
}

function parseHexByte(raw: string, fallback: number): number {
  const n = Number.parseInt(raw.trim().replace(/^0x/i, ''), 16);
  return Number.isFinite(n) ? Math.min(MAX_BYTE_VALUE, Math.max(0, n)) : fallback;
}

function formatByteHex(value: number): string {
  return value.toString(16).toUpperCase().padStart(2, '0');
}

const IrKeyEditorForm: React.FC<{
  readonly keyItem: DynamicRemoteKey;
  readonly onClose: () => void;
  readonly onSave: (updated: DynamicRemoteKey) => void;
  readonly onDelete: (keyId: string) => void;
}> = ({ keyItem, onClose, onSave, onDelete }) => {
  const { t } = useTranslation();
  const [label, setLabel] = useState(keyItem.label);
  const [section, setSection] = useState<KeySection>(keyItem.section);
  const [protocol, setProtocol] = useState<KeyProtocol>(keyItem.protocol);
  const [devHex, setDevHex] = useState(formatByteHex(keyItem.device));
  const [subHex, setSubHex] = useState(formatByteHex(keyItem.subdevice));
  const [obcHex, setObcHex] = useState(formatByteHex(keyItem.obc));
  const [prontoHex, setProntoHex] = useState(keyItem.pronto_hex ?? '');
  const [tone, setTone] = useState<KeyTone>(keyItem.tone);
  const [confirmRequired, setConfirmRequired] = useState(keyItem.confirm_required);
  const [message, setMessage] = useState<string | null>(null);

  const applyKeyChanges = () => {
    const dev = parseHexByte(devHex, keyItem.device);
    const sub = parseHexByte(subHex, keyItem.subdevice);
    const obc = parseHexByte(obcHex, keyItem.obc);
    const wire =
      protocol === 'KASEIKYO'
        ? [KASEIKYO_HEADER_BYTE0, KASEIKYO_HEADER_BYTE1, dev, sub, obc, dev ^ sub ^ obc]
            .map(formatByteHex)
            .join(' ')
        : 'PRONTO RAW';

    onSave({
      ...keyItem,
      label: label.trim() || keyItem.label,
      section,
      protocol,
      device: dev,
      subdevice: sub,
      obc,
      pronto_hex: protocol === 'PRONTO_RAW' ? prontoHex.trim() : null,
      tone,
      confirm_required: confirmRequired,
      wire_preview: wire,
    });
    setMessage(t('common.success'));
    onClose();
  };

  return (
    <DialogContent className="max-w-lg font-mono">
      <DialogHeader>
        <DialogTitle>{t('irCommander.editor.title')}</DialogTitle>
        <DialogDescription>{t('irCommander.editor.subtitle')}</DialogDescription>
      </DialogHeader>

      <IrKeyEditorFields
        label={label}
        onLabelChange={setLabel}
        section={section}
        onSectionChange={setSection}
        protocol={protocol}
        onProtocolChange={setProtocol}
        devHex={devHex}
        onDevHexChange={setDevHex}
        subHex={subHex}
        onSubHexChange={setSubHex}
        obcHex={obcHex}
        onObcHexChange={setObcHex}
        prontoHex={prontoHex}
        onProntoHexChange={setProntoHex}
        tone={tone}
        onToneChange={setTone}
        confirmRequired={confirmRequired}
        onConfirmRequiredChange={setConfirmRequired}
      />

      <DialogFooter className="gap-2 sm:justify-between">
        <Button
          type="button"
          variant="destructive"
          size="sm"
          onClick={() => {
            onDelete(keyItem.id);
            onClose();
          }}
          className="gap-1.5"
        >
          <Trash2 className="w-3.5 h-3.5" />
          {t('irCommander.editor.deleteBtn')}
        </Button>
        <div className="flex gap-2">
          <Button type="button" variant="outline" size="sm" onClick={onClose}>
            {t('common.cancel')}
          </Button>
          <Button type="button" size="sm" onClick={applyKeyChanges} data-testid="ir-edit-save-btn">
            {t('irCommander.editor.saveBtn')}
          </Button>
        </div>
      </DialogFooter>
      {message && (
        <output className="block">
          <Alert variant="success">
            <AlertDescription>{message}</AlertDescription>
          </Alert>
        </output>
      )}
    </DialogContent>
  );
};

export const IrKeyEditorDialog: React.FC<IrKeyEditorDialogProps> = ({
  keyItem,
  onClose,
  onSave,
  onDelete,
}) => {
  if (!keyItem) return null;

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <IrKeyEditorForm
        key={keyItem.id}
        keyItem={keyItem}
        onClose={onClose}
        onSave={onSave}
        onDelete={onDelete}
      />
    </Dialog>
  );
};
