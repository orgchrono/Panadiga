import React from 'react';
import { RefreshCw } from 'lucide-react';
import { Button, EmptyState, Input } from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';

export interface ExpressPicoPortFieldProps {
  readonly picoPorts: readonly string[];
  readonly picoPortsLoading: boolean;
  readonly picoPortInput: string;
  readonly onChangePortInput: (port: string) => void;
  readonly onRefreshPorts: () => void;
  readonly inputId: string;
  readonly inputTestId: string;
  readonly refreshTestId?: string;
  readonly headerTitle?: string;
}

export const ExpressPicoPortField: React.FC<ExpressPicoPortFieldProps> = ({
  picoPorts,
  picoPortsLoading,
  picoPortInput,
  onChangePortInput,
  onRefreshPorts,
  inputId,
  inputTestId,
  refreshTestId,
  headerTitle,
}) => {
  const { t } = useTranslation();

  const refreshBtn = (
    <Button
      type="button"
      size="sm"
      variant="ghost"
      data-testid={refreshTestId}
      disabled={picoPortsLoading}
      onClick={onRefreshPorts}
      className="h-6 px-2 text-[11px] gap-1"
    >
      <RefreshCw className={picoPortsLoading ? 'w-3 h-3 animate-spin' : 'w-3 h-3'} />
      <span>{t('express.u99Mission.refreshPortsBtn')}</span>
    </Button>
  );

  return (
    <div className="space-y-2.5">
      {headerTitle ? (
        <div className="flex items-center justify-between gap-2">
          <h3 className="text-xs font-mono font-bold text-cyan-300">{headerTitle}</h3>
          {refreshBtn}
        </div>
      ) : null}

      <div className="space-y-1.5">
        <div className="flex items-center justify-between gap-2">
          <label htmlFor={inputId} className="text-[11px] font-mono text-slate-400">
            {t('express.u99Mission.portLabel')}
          </label>
          {headerTitle ? null : refreshBtn}
        </div>
        <Input
          id={inputId}
          data-testid={inputTestId}
          value={picoPortInput}
          onChange={e => onChangePortInput(e.target.value)}
        />
      </div>

      {picoPorts.length === 0 ? (
        <EmptyState compact title={t('express.u99Mission.emptyPortsHint')} />
      ) : (
        <div className="flex flex-wrap gap-1.5">
          {picoPorts.map(port => (
            <Button
              key={port}
              type="button"
              size="sm"
              variant={picoPortInput === port ? 'default' : 'outline'}
              onClick={() => onChangePortInput(port)}
              className="h-7 px-2 text-xs font-mono"
            >
              {port}
            </Button>
          ))}
        </div>
      )}
    </div>
  );
};
