import { afterEach, describe, expect, it, vi } from 'vitest';
import { getInstalledTestIpcBridge, installTestIpcBridge } from '@/test/mocks/testHostBridges';
import { requestOperationNonce } from './benchStreamService';
import { invokeCommandValidated, listenEvent } from './ipc';
import { booleanSchema, stringSchema } from './ipcSchemas';
import { getGdbBridgeStatus, getPicoStatus } from './picoService';
import { analyzeFlashDump } from './storageCryptoService';
import { authorizeProfileCapability } from './vaultService';

const previousBridge = getInstalledTestIpcBridge();

afterEach(() => {
  installTestIpcBridge(previousBridge);
  vi.restoreAllMocks();
});

describe('IPC runtime Zod validation boundary (A-25)', () => {
  it('accepts valid payloads and rejects drifted IPC responses fail-closed', async () => {
    installTestIpcBridge({
      invoke: async <T>(cmd: string): Promise<T> => {
        const raw: unknown =
          cmd === 'ok_text'
            ? 'P7501 READY'
            : cmd === 'pico_get_status'
              ? { connected: true, vdd_volts: 'corrupt-nan' }
              : { unexpected: true };
        return raw as T;
      },
      listen: () => () => {},
    });

    await expect(invokeCommandValidated('ok_text', stringSchema)).resolves.toBe('P7501 READY');
    await expect(invokeCommandValidated('bad_bool', booleanSchema)).rejects.toThrow(/bad_bool/);
    await expect(getPicoStatus('COM10')).rejects.toThrow(/pico_get_status/);
    await expect(getGdbBridgeStatus()).rejects.toThrow(/get_gdb_bridge_status_command/);
    await expect(analyzeFlashDump('nvram.bin')).rejects.toThrow(/analyze_flash_dump/);
    await expect(
      requestOperationNonce({
        opKind: 'nor_write',
        target: 'SA134..SA141',
        inputSha256: '0'.repeat(64),
      }),
    ).rejects.toThrow(/request_operation_nonce/);
    await expect(
      authorizeProfileCapability('DMR-EH55', 'inspect_read_only'),
    ).rejects.toThrow(/authorize_profile_capability_command/);
  });

  it('drops malformed external event payloads while delivering valid ones', async () => {
    const callbacks: Array<(payload: unknown) => void> = [];
    installTestIpcBridge({
      invoke: async <T>(): Promise<T> => {
        const raw: unknown = null;
        return raw as T;
      },
      listen: <T>(_eventName: string, cb: (payload: T) => void) => {
        callbacks.push((payload: unknown) => cb(payload as T));
        return () => {};
      },
    });

    const received: boolean[] = [];
    const unlisten = await listenEvent('nvram://cleaned', (cleaned) => {
      received.push(cleaned);
    });

    callbacks.forEach((cb) => {
      cb({ hacked: 'string-instead-of-boolean' });
      cb(true);
    });

    unlisten();
    expect(received).toEqual([true]);
  });
});
