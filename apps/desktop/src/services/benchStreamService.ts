/**
 * @file services/benchStreamService.ts
 * @brief Typed unidirectional `"panadiga://bench-event"` stream + pull snapshot + ephemeral operation nonces (`Plano B`).
 */

import { SPANSION_BGO_SECTOR_RANGE_LABEL } from '@/constants';
import {
  SSOT_BENCH_STREAM_LIMITS,
  SSOT_IPC_EVENTS,
  type BenchEventEnvelope,
  type BenchOpKind,
  type BenchSnapshot,
  type OperationNonceChallenge,
} from '@/models/generated/ssot';
import { computeCanonicalNonceDigest } from '@/utils/nonceDigest';
import { invokeCommandValidated, listenEvent } from './ipc';
import { benchSnapshotSchema, operationNonceChallengeSchema } from './ipcSchemas';
import { logger } from '@/utils/logger';

export interface RequestOperationNonceInput {
  readonly opKind: BenchOpKind;
  readonly target: string;
  readonly inputSha256: string;
}

export interface BenchStreamCallbacks {
  readonly onSnapshot: (snapshot: BenchSnapshot) => void;
  readonly onEvent: (envelope: BenchEventEnvelope) => void;
  readonly onResync?: (expectedSeq: number, receivedSeq: number) => void;
}

/**
 * Mints a single-use short-lived confirmation nonce bound to exact physical parameters.
 */
export const requestOperationNonce = (
  request: RequestOperationNonceInput,
): Promise<OperationNonceChallenge> =>
  invokeCommandValidated<OperationNonceChallenge>(
    'request_operation_nonce',
    operationNonceChallengeSchema,
    { request },
  );

/**
 * Shared DRY helper returning `existingNonceId` if provided or minting a canonical SHA-256 nonce
 * bound to `(opKind, target, "panadiga-nonce-v1:{domain}:{payload}")` for destructive Tauri IPC calls.
 */
export async function mintCanonicalOperationNonce(
  opKind: BenchOpKind,
  target: string,
  domain: string,
  payload: string,
  existingNonceId?: string,
): Promise<string | undefined> {
  const cleanExisting = existingNonceId?.trim();
  if (cleanExisting) {
    return cleanExisting;
  }
  const inputSha256 = computeCanonicalNonceDigest(domain, payload);
  const challenge = await requestOperationNonce({
    opKind,
    target,
    inputSha256,
  });
  return challenge?.nonce_id;
}

/**
 * Shared DRY helper requesting an ephemeral `nor_write` authorization nonce for EH55 live BGO repair.
 */
export const requestLiveBgoNonce = (
  norPath?: string,
  planPath?: string,
): Promise<OperationNonceChallenge> => {
  const inputSha256 = computeCanonicalNonceDigest(
    'bgo_repair',
    norPath?.trim() || planPath?.trim() || 'live_plan',
  );
  return requestOperationNonce({
    opKind: 'nor_write',
    target: SPANSION_BGO_SECTOR_RANGE_LABEL,
    inputSha256,
  });
};

/**
 * Pulls the latest atomic backend snapshot from `get_bench_snapshot`.
 */
export const getBenchSnapshot = (): Promise<BenchSnapshot> =>
  invokeCommandValidated<BenchSnapshot>('get_bench_snapshot', benchSnapshotSchema);

/**
 * Subscribes directly to raw throttled envelopes on `"panadiga://bench-event"`.
 */
export const subscribeBenchStream = (
  handler: (envelope: BenchEventEnvelope) => void,
): Promise<() => void> => listenEvent(SSOT_IPC_EVENTS.BENCH_STREAM, handler);

function insertSortedEnvelope(
  acc: readonly BenchEventEnvelope[],
  item: BenchEventEnvelope,
): readonly BenchEventEnvelope[] {
  const splitAt = acc.findIndex(existing => existing.seq > item.seq);
  return splitAt < 0
    ? [...acc, item]
    : [...acc.slice(0, splitAt), item, ...acc.slice(splitAt)];
}

function createBenchStreamCursor() {
  let hydrated = false;
  let resyncing = false;
  let lastSeq = 0;

  return {
    isHydrated: (): boolean => hydrated,
    isResyncing: (): boolean => resyncing,
    getLastSeq: (): number => lastSeq,
    beginResync: (): void => {
      resyncing = true;
    },
    abortResync: (): void => {
      resyncing = false;
    },
    markHydrated: (seq: number): void => {
      hydrated = true;
      resyncing = false;
      lastSeq = seq;
    },
    advanceSeq: (seq: number): void => {
      lastSeq = seq;
    },
  };
}

/**
 * Subscribes to `"panadiga://bench-event"` BEFORE pulling `get_bench_snapshot()`,
 * dropping stale envelopes (`seq <= snap.seq`) and automatically resyncing on sequence gaps.
 */
export async function subscribeBenchStreamWithSnapshot(
  callbacks: BenchStreamCallbacks,
): Promise<() => void> {
  const controller = new AbortController();
  const buffered = new Map<number, BenchEventEnvelope>();
  const cursor = createBenchStreamCursor();

  const bufferEnvelope = (env: BenchEventEnvelope): void => {
    if (buffered.size >= SSOT_BENCH_STREAM_LIMITS.logBufferCapLines) {
      const oldestKey = buffered.keys().next().value;
      if (oldestKey !== undefined) {
        buffered.delete(oldestKey);
      }
    }
    buffered.set(env.seq, env);
  };

  const triggerResync = async (): Promise<void> => {
    if (cursor.isResyncing() || controller.signal.aborted) {
      return;
    }
    cursor.beginResync();
    try {
      await pullSnapshotAndDrain();
    } catch (err) {
      cursor.abortResync();
      logger.warn('BENCH_STREAM', 'Failed resyncing bench stream snapshot', err);
    }
  };

  const processEnvelope = (env: BenchEventEnvelope): void => {
    if (controller.signal.aborted) {
      return;
    }
    if (!cursor.isHydrated() || cursor.isResyncing()) {
      bufferEnvelope(env);
      return;
    }
    const lastSeq = cursor.getLastSeq();
    if (env.seq <= lastSeq) {
      return;
    }
    const expectedSeq = lastSeq + 1;
    if (env.seq !== expectedSeq) {
      callbacks.onResync?.(expectedSeq, env.seq);
      bufferEnvelope(env);
      void triggerResync();
      return;
    }
    cursor.advanceSeq(env.seq);
    callbacks.onEvent(env);
  };

  const pullSnapshotAndDrain = async (): Promise<void> => {
    const snap = await getBenchSnapshot();
    if (controller.signal.aborted) {
      return;
    }
    cursor.markHydrated(snap.seq);
    callbacks.onSnapshot(snap);
    const orderedPending = Array.from(buffered.values()).reduce<readonly BenchEventEnvelope[]>(
      insertSortedEnvelope,
      [],
    );
    buffered.clear();
    orderedPending.forEach(item => {
      if (!controller.signal.aborted) {
        processEnvelope(item);
      }
    });
  };

  const unlisten = await subscribeBenchStream(processEnvelope);
  if (controller.signal.aborted) {
    unlisten();
    return () => {};
  }

  try {
    await pullSnapshotAndDrain();
  } catch (err) {
    unlisten();
    throw err;
  }

  return () => {
    controller.abort();
    buffered.clear();
    unlisten();
  };
}
