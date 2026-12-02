/**
 * @file utils/idGenerator.ts
 * @brief Imperative-shell unique ID generators backed by Web Crypto / monotonic clock (kept separate from pure formatters).
 */

const ID_RADIX = 36;
const UUID_SEGMENT_LEN = 8;
const USEC_PER_MS = 1000;

function generateStatelessToken(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return crypto.randomUUID().slice(0, UUID_SEGMENT_LEN);
  }
  const stamp = Date.now().toString(ID_RADIX);
  const perf =
    typeof performance !== 'undefined'
      ? Math.floor(performance.now() * USEC_PER_MS).toString(ID_RADIX)
      : '0';
  return `${stamp}-${perf}`;
}

/**
 * Closure factory producing prefix-scoped unique IDs without mutable counters.
 */
export const createIdGenerator = (prefix = 'id'): (() => string) => () =>
  `${prefix}-${generateStatelessToken()}`;

/**
 * Prefix-scoped unique ID generator free of mutable counters.
 */
export const nextUniqueId = (prefix = 'id'): string => `${prefix}-${generateStatelessToken()}`;
