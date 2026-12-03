import { describe, expect, it, vi } from 'vitest';
import { createBleReplyWaiter, createSerializedBleReplyQueue } from './bleReplyWaiter';
import { isBleReplyComplete, splitGattChunks } from './bleService';

const SAMPLE_LONG_COMMAND = 'PANARSP NORUNLOCK:CONFIRM_UPPER_NOR JEDEC_ERASE:84200000\n';
const BLE_ATT_MTU23_CHUNK = 20;
const EXPECTED_CHUNK_COUNT = 3;

describe('bleService framing and GATT MTU chunking', () => {
  it('splits commands longer than 20 bytes into <=20B BLE 4.2 ATT_MTU chunks', () => {
    const encoded = new TextEncoder().encode(SAMPLE_LONG_COMMAND);
    const chunks = splitGattChunks(encoded, BLE_ATT_MTU23_CHUNK);
    expect(chunks).toHaveLength(EXPECTED_CHUNK_COUNT);
    chunks.forEach(chunk => {
      expect(chunk.byteLength).toBeLessThanOrEqual(BLE_ATT_MTU23_CHUNK);
    });
    const reassembled = new TextDecoder().decode(
      new Uint8Array(chunks.flatMap(chunk => Array.from(chunk))),
    );
    expect(reassembled).toBe(SAMPLE_LONG_COMMAND);
  });

  it('requires SSOT terminal framing (@PICO_RES / @P7501_RES newline, prompt, or legacy line) before completing', () => {
    expect(isBleReplyComplete('')).toBe(false);
    expect(isBleReplyComplete('VDD: 3.28V (OK)\n')).toBe(false);
    // Bootloader "DDR CHECK: OK" must NEVER terminate BOOTCAP/DIAGWATCH prematurely!
    expect(isBleReplyComplete('DDR CHECK: OK\r\n***** Loader ver0.61 *****\r\n')).toBe(false);
    // Partial line without trailing newline must not terminate across 20B BLE chunks
    expect(isBleReplyComplete('JOB: OK')).toBe(false);
    // Structured @PICO_IDENT / @P7501_IDENT frame must wait for @PICO_RES / @P7501_RES or prompt
    expect(
      isBleReplyComplete('@PICO_IDENT model=DMR-EH55\nIDENTIFY: OK (model=DMR-EH55)\n'),
    ).toBe(false);
    expect(isBleReplyComplete('@PICO_RES cmd=STATUS status=OK')).toBe(false);
    expect(isBleReplyComplete('@PICO_RES cmd=STATUS status=OK code=0 elapsed_us=100\n')).toBe(true);
    expect(isBleReplyComplete('@P7501_RES cmd=STATUS status=OK')).toBe(false);
    expect(isBleReplyComplete('@P7501_RES cmd=STATUS status=OK code=0 elapsed_us=100\n')).toBe(true);
    expect(isBleReplyComplete('VDD: 3.28V (OK)\nPICO> ')).toBe(true);
    expect(isBleReplyComplete('VDD: 3.28V (OK)\nP7501> ')).toBe(true);
    expect(isBleReplyComplete('PONG\n')).toBe(true);
    expect(isBleReplyComplete('JOB: ERROR code=E05\n')).toBe(true);
  });

  it('detaches synchronous onReceive subscriptions cleanly before settling', async () => {
    const offSpy = vi.fn();
    const reply = await createBleReplyWaiter(
      (cb) => {
        cb('@PICO_RES cmd=PING status=OK\n');
        return offSpy;
      },
      async () => {},
      'PING',
      1000,
    );
    expect(reply).toBe('@PICO_RES cmd=PING status=OK');
    expect(offSpy).toHaveBeenCalledTimes(1);
  });

  it('serializes overlapping BLE operations sequentially without interleaving', async () => {
    const enqueue = createSerializedBleReplyQueue();
    const trace: string[] = [];
    let releaseFirst!: () => void;
    const firstGate = new Promise<void>((resolve) => {
      releaseFirst = resolve;
    });

    const p1 = enqueue(async () => {
      trace.push('start-1');
      await firstGate;
      trace.push('end-1');
      return 1;
    });
    const p2 = enqueue(async () => {
      trace.push('start-2');
      trace.push('end-2');
      return 2;
    });

    await Promise.resolve();
    expect(trace).toEqual(['start-1']);
    releaseFirst();

    await expect(Promise.all([p1, p2])).resolves.toEqual([1, 2]);
    expect(trace).toEqual(['start-1', 'end-1', 'start-2', 'end-2']);
  });

  it('aborts pending BLE waiter immediately on disconnect signal and on synchronous send throw', async () => {
    const ac = new AbortController();
    const offAbortSpy = vi.fn();
    const pending = createBleReplyWaiter(
      () => offAbortSpy,
      () => new Promise(() => {}),
      'STATUS',
      5000,
      ac.signal,
    );
    ac.abort();
    await expect(pending).rejects.toThrow(/BLE/);
    expect(offAbortSpy).toHaveBeenCalledTimes(1);

    const offThrowSpy = vi.fn();
    await expect(
      createBleReplyWaiter(
        () => offThrowSpy,
        () => {
          throw new Error('sync write failure');
        },
        'STATUS',
        5000,
      ),
    ).rejects.toThrow('sync write failure');
    expect(offThrowSpy).toHaveBeenCalledTimes(1);
  });

  it('rejects partial non-empty incomplete BLE replies on timeout instead of resolving truncated chunks', async () => {
    vi.useFakeTimers();
    try {
      const listeners: Array<(chunk: string) => void> = [];
      const unsubscribe = vi.fn();
      const pending = createBleReplyWaiter(
        (cb) => {
          listeners.push(cb);
          return unsubscribe;
        },
        () => Promise.resolve(),
        'STATUS',
        1200,
      );
      listeners.forEach((cb) => cb('@PICO_EVT boot stage=partial\nno terminator yet'));
      await Promise.all([
        expect(pending).rejects.toThrow(/1200|timeout/i),
        vi.advanceTimersByTimeAsync(1250),
      ]);
      expect(unsubscribe).toHaveBeenCalledTimes(1);
    } finally {
      vi.useRealTimers();
    }
  });
});
