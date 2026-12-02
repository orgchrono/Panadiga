import React from 'react';
import {
  Alert,
  AlertDescription,
  Badge,
  Button,
  EmptyState,
  Input,
  Select,
} from '@/components/ui';
import { useTranslation } from '@/i18n/useTranslation';
import type { VaultArtifactRecord, VaultBucket, VaultSessionManifest } from '@/models';

const SHA_PREFIX_LEN = 12;

const BucketArtifactList: React.FC<{
  readonly testId: string;
  readonly title: string;
  readonly emptyText: string;
  readonly items: readonly VaultArtifactRecord[];
  readonly accentClass: string;
}> = ({ testId, title, emptyText, items, accentClass }) => (
  <div data-testid={testId} className="rounded-lg border border-slate-800 bg-slate-950/80 p-3 space-y-2">
    <div className="flex items-center justify-between">
      <span className={`text-xs font-mono font-bold ${accentClass}`}>{title}</span>
      <Badge variant="secondary" className="text-[10px] font-mono">{items.length}</Badge>
    </div>
    {items.length === 0 ? (
      <EmptyState compact title={emptyText} />
    ) : (
      <ul className="space-y-1 text-[11px] font-mono text-slate-300">
        {items.map(item => (
          <li key={item.id} className="flex items-center justify-between gap-2 truncate">
            <span className="truncate">{item.filename}</span>
            <span className="text-slate-500">{item.sha256.slice(0, SHA_PREFIX_LEN)}</span>
          </li>
        ))}
      </ul>
    )}
  </div>
);

export interface VaultSegregatedBucketsCardProps {
  readonly activeSession: VaultSessionManifest | null;
  readonly ingestPathInput: string;
  readonly onChangeIngestPathInput: (path: string) => void;
  readonly ingestBucketOverride: 'auto' | VaultBucket;
  readonly onChangeIngestBucketOverride: (bucket: 'auto' | VaultBucket) => void;
  readonly ingestBusy: boolean;
  readonly ingestError: string | null;
  readonly onIngestIntoVault: () => void;
}

export const VaultSegregatedBucketsCard: React.FC<VaultSegregatedBucketsCardProps> = ({
  activeSession,
  ingestPathInput,
  onChangeIngestPathInput,
  ingestBucketOverride,
  onChangeIngestBucketOverride,
  ingestBusy,
  ingestError,
  onIngestIntoVault,
}) => {
  const { t } = useTranslation();

  return (
    <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-4 space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h3 className="text-xs font-mono font-bold text-cyan-300">
          {t('express.vault.step4VaultTitle')}
        </h3>
        <span className="text-[11px] font-mono text-slate-400">{t('express.vault.segregationRule')}</span>
      </div>

      <div className="flex flex-col sm:flex-row gap-2">
        <Input
          aria-label={t('express.vault.ingestPathLabel')}
          data-testid="express-vault-ingest-input"
          value={ingestPathInput}
          onChange={e => onChangeIngestPathInput(e.target.value)}
          placeholder={t('express.vault.ingestPlaceholder')}
          className="flex-1"
        />
        <Select
          aria-label={t('express.vault.bucketOverrideLabel')}
          data-testid="express-vault-ingest-bucket"
          value={ingestBucketOverride}
          onChange={e => {
            const v = e.target.value;
            const parsed: 'auto' | VaultBucket =
              v === 'raw' || v === 'frm' || v === 'recompiled' ? v : 'auto';
            onChangeIngestBucketOverride(parsed);
          }}
          className="sm:w-44"
        >
          <option value="auto">{t('express.vault.bucketAuto')}</option>
          <option value="raw">{t('express.vault.bucketRawOption')}</option>
          <option value="frm">{t('express.vault.bucketFrmOption')}</option>
        </Select>
        <Button
          type="button"
          variant="secondary"
          data-testid="express-vault-ingest-btn"
          disabled={ingestBusy}
          onClick={onIngestIntoVault}
        >
          {t('express.vault.ingestBtn')}
        </Button>
      </div>

      {ingestError && (
        <Alert variant="destructive" data-testid="express-vault-ingest-error" className="py-2">
          <AlertDescription className="text-xs font-mono">{ingestError}</AlertDescription>
        </Alert>
      )}

      <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
        <BucketArtifactList
          testId="express-vault-bucket-raw"
          title={t('express.vault.bucketRawTitle')}
          emptyText={t('express.vault.emptyBucket')}
          items={activeSession?.rawArtifacts ?? []}
          accentClass="text-amber-300"
        />
        <BucketArtifactList
          testId="express-vault-bucket-frm"
          title={t('express.vault.bucketFrmTitle')}
          emptyText={t('express.vault.emptyBucket')}
          items={activeSession?.frmArtifacts ?? []}
          accentClass="text-cyan-300"
        />
        <BucketArtifactList
          testId="express-vault-bucket-recompiled"
          title={t('express.vault.bucketRecompiledTitle')}
          emptyText={t('express.vault.emptyBucket')}
          items={activeSession?.recompiledArtifacts ?? []}
          accentClass="text-emerald-300"
        />
      </div>
    </div>
  );
};
