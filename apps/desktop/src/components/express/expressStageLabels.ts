import type { TranslationKey } from '@/i18n/useTranslation';

type ExpressTranslator = (key: TranslationKey, options?: Record<string, unknown>) => string;

interface StageRule {
  readonly tokens: readonly string[];
  readonly key: TranslationKey;
}

const SD_STAGE_RULES: readonly StageRule[] = [
  { tokens: ['synth'], key: 'express.sdMission.stages.synthesize' },
  { tokens: ['inspect', 'fat16'], key: 'express.sdMission.stages.inspectFat16' },
  { tokens: ['write'], key: 'express.sdMission.stages.writeDevice' },
  { tokens: ['readback', 'verify'], key: 'express.sdMission.stages.readbackVerify' },
  { tokens: ['done', 'complete'], key: 'express.sdMission.stages.done' },
];

const U99_STAGE_RULES: readonly StageRule[] = [
  { tokens: ['connect', 'bridge', 'panamon'], key: 'express.u99Mission.stages.connectBridge' },
  { tokens: ['backup', 'read'], key: 'express.u99Mission.stages.backupRead' },
  { tokens: ['erase', 'clean'], key: 'express.u99Mission.stages.eraseSector' },
  { tokens: ['verify', 'ff'], key: 'express.u99Mission.stages.verifyFf' },
  { tokens: ['done', 'complete'], key: 'express.u99Mission.stages.done' },
];

const HDD_STAGE_RULES: readonly StageRule[] = [
  { tokens: ['backup'], key: 'express.guidedSetup.stages.backup' },
  { tokens: ['write', 'flash'], key: 'express.guidedSetup.stages.write' },
  { tokens: ['verify', 'readback', 'sha256'], key: 'express.guidedSetup.stages.verify' },
  { tokens: ['done', 'complete'], key: 'express.guidedSetup.stages.done' },
];

function resolveStageKey(
  rawStage: string,
  rules: readonly StageRule[],
  fallbackKey: TranslationKey,
): TranslationKey {
  const lower = rawStage.toLowerCase();
  const matched = rules.find((rule) => rule.tokens.some((token) => lower.includes(token)));
  return matched ? matched.key : fallbackKey;
}

export function formatSdStageLabel(rawStage: string, t: ExpressTranslator): string {
  return t(resolveStageKey(rawStage, SD_STAGE_RULES, 'express.sdMission.stages.generic'));
}

export function formatSdCardClassLabel(cardClass: string, t: ExpressTranslator): string {
  const upper = cardClass.toUpperCase();
  if (upper.includes('SDXC')) return t('express.sdMission.cardClass.sdxc');
  if (upper.includes('SDHC')) return t('express.sdMission.cardClass.sdhc');
  if (upper.includes('SDSC')) return t('express.sdMission.cardClass.sdsc');
  return t('express.sdMission.cardClass.unknown');
}

export function formatSdAdvisoryDetail(isSdxcWarning: boolean, t: ExpressTranslator): string {
  return isSdxcWarning ? t('express.sdMission.sdxcWarningDesc') : '';
}

export function formatU99StageLabel(rawStage: string, t: ExpressTranslator): string {
  return t(resolveStageKey(rawStage, U99_STAGE_RULES, 'express.u99Mission.stages.generic'));
}

export function formatHddStageLabel(rawStage: string, t: ExpressTranslator): string {
  return t(resolveStageKey(rawStage, HDD_STAGE_RULES, 'express.guidedSetup.stages.generic'));
}
