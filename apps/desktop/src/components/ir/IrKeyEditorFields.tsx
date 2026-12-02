import React from 'react';
import { Input, Select, Switch } from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';
import type { KeyProtocol, KeySection, KeyTone } from '@/models/ir';
import { oneOfGuard } from '@/utils/typeGuards';
import { KEY_SECTION_ORDER } from './irToneStyles';

export const KEY_TONES: readonly KeyTone[] = [
  'NEUTRAL',
  'PRIMARY',
  'INFO',
  'SUCCESS',
  'WARNING',
  'DANGER',
  'DANGER_DARK',
  'ACCENT',
];

const isKeySection = oneOfGuard(KEY_SECTION_ORDER);
const isKeyProtocol = oneOfGuard(['KASEIKYO', 'PRONTO_RAW'] as const);
const isKeyTone = oneOfGuard(KEY_TONES);

export interface IrKeyEditorFieldsProps {
  readonly label: string;
  readonly onLabelChange: (next: string) => void;
  readonly section: KeySection;
  readonly onSectionChange: (next: KeySection) => void;
  readonly protocol: KeyProtocol;
  readonly onProtocolChange: (next: KeyProtocol) => void;
  readonly devHex: string;
  readonly onDevHexChange: (next: string) => void;
  readonly subHex: string;
  readonly onSubHexChange: (next: string) => void;
  readonly obcHex: string;
  readonly onObcHexChange: (next: string) => void;
  readonly prontoHex: string;
  readonly onProntoHexChange: (next: string) => void;
  readonly tone: KeyTone;
  readonly onToneChange: (next: KeyTone) => void;
  readonly confirmRequired: boolean;
  readonly onConfirmRequiredChange: (next: boolean) => void;
}

export const IrKeyEditorFields: React.FC<IrKeyEditorFieldsProps> = ({
  label,
  onLabelChange,
  section,
  onSectionChange,
  protocol,
  onProtocolChange,
  devHex,
  onDevHexChange,
  subHex,
  onSubHexChange,
  obcHex,
  onObcHexChange,
  prontoHex,
  onProntoHexChange,
  tone,
  onToneChange,
  confirmRequired,
  onConfirmRequiredChange,
}) => {
  const { t } = useTranslation();
  return (
    <div className="space-y-3 text-xs">
      <div>
        <label htmlFor="ir-edit-label" className="text-slate-400 block mb-1">
          {t('irCommander.editor.label')}
        </label>
        <Input
          id="ir-edit-label"
          value={label}
          onChange={(e) => onLabelChange(e.target.value)}
          data-testid="ir-edit-label-input"
        />
      </div>

      <div className="grid grid-cols-2 gap-3">
        <div>
          <label htmlFor="ir-edit-section" className="text-slate-400 block mb-1">
            {t('irCommander.editor.section')}
          </label>
          <Select
            id="ir-edit-section"
            value={section}
            onChange={(e) => {
              if (isKeySection(e.target.value)) onSectionChange(e.target.value);
            }}
          >
            {KEY_SECTION_ORDER.length === 0 ? (
              <option value="CUSTOM">CUSTOM</option>
            ) : (
              KEY_SECTION_ORDER.map((s) => (
                <option key={s} value={s}>
                  {s}
                </option>
              ))
            )}
          </Select>
        </div>
        <div>
          <label htmlFor="ir-edit-protocol" className="text-slate-400 block mb-1">
            {t('irCommander.editor.protocol')}
          </label>
          <Select
            id="ir-edit-protocol"
            value={protocol}
            onChange={(e) => {
              if (isKeyProtocol(e.target.value)) onProtocolChange(e.target.value);
            }}
          >
            <option value="KASEIKYO">{t('irCommander.editorExtra.kaseikyoOption')}</option>
            <option value="PRONTO_RAW">{t('irCommander.editorExtra.prontoOption')}</option>
          </Select>
        </div>
      </div>

      {protocol === 'KASEIKYO' ? (
        <div className="grid grid-cols-3 gap-2">
          <div>
            <label htmlFor="ir-edit-dev" className="text-slate-400 block mb-1">
              {t('irCommander.editorExtra.devLabel')}
            </label>
            <Input id="ir-edit-dev" value={devHex} onChange={(e) => onDevHexChange(e.target.value)} />
          </div>
          <div>
            <label htmlFor="ir-edit-sub" className="text-slate-400 block mb-1">
              {t('irCommander.editorExtra.subLabel')}
            </label>
            <Input id="ir-edit-sub" value={subHex} onChange={(e) => onSubHexChange(e.target.value)} />
          </div>
          <div>
            <label htmlFor="ir-edit-obc" className="text-slate-400 block mb-1">
              {t('irCommander.editorExtra.obcLabel')}
            </label>
            <Input id="ir-edit-obc" value={obcHex} onChange={(e) => onObcHexChange(e.target.value)} />
          </div>
        </div>
      ) : (
        <div>
          <label htmlFor="ir-edit-pronto" className="text-slate-400 block mb-1">
            {t('irCommander.editorExtra.prontoLabel')}
          </label>
          <Input
            id="ir-edit-pronto"
            value={prontoHex}
            onChange={(e) => onProntoHexChange(e.target.value)}
            placeholder={t('irCommander.editorExtra.prontoPlaceholder')}
          />
        </div>
      )}

      <div className="grid grid-cols-2 gap-3 items-center">
        <div>
          <label htmlFor="ir-edit-tone" className="text-slate-400 block mb-1">
            {t('irCommander.editor.tone')}
          </label>
          <Select
            id="ir-edit-tone"
            value={tone}
            onChange={(e) => {
              if (isKeyTone(e.target.value)) onToneChange(e.target.value);
            }}
          >
            {KEY_TONES.map((k) => (
              <option key={k} value={k}>
                {k}
              </option>
            ))}
          </Select>
        </div>
        <label className="flex items-center justify-between gap-2 pt-4 cursor-pointer">
          <span className="text-slate-300">{t('irCommander.editor.confirmGuard')}</span>
          <Switch checked={confirmRequired} onCheckedChange={onConfirmRequiredChange} />
        </label>
      </div>
    </div>
  );
};
