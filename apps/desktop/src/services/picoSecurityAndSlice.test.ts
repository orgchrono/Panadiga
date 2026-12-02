import { describe, expect, it } from 'vitest';
import {
  appendPicoSessionSerialLog,
  picoSessionReducer,
} from '@/store/slices/picoSessionSlice';
import { handleMockCommand } from '@/test/mocks/mockDispatcher';
import { computeCanonicalNonceDigest } from '@/utils/nonceDigest';
import { mintCanonicalOperationNonce, requestOperationNonce } from './benchStreamService';
import {
  executePicoDiagnostic,
  sendSc0BridgeInput,
  setPicoBreakinMode,
  startGdbBridge,
  startSc0Bridge,
  triggerPicoBootselReboot,
} from './picoService';

describe('Plano B canonical nonces, Pico diagnostic/bridge guards, and serial log cap', () => {
  it('enforces 64-char SHA-256 nonces in requestOperationNonce and guards pico_execute_diagnostic', async () => {
    await expect(
      requestOperationNonce({
        opKind: 'nor_write',
        target: 'COM10',
        inputSha256: 'short-placeholder',
      }),
    ).rejects.toThrow(/64 hex/i);

    await expect(executePicoDiagnostic('COM10', 'UARTSEND', 'MW 0xC000100C 0')).rejects.toThrow(
      /lethal_mmio/i,
    );
    await expect(executePicoDiagnostic('COM10', 'BOOTSEL', null)).rejects.toThrow(/nonce/i);
    await expect(executePicoDiagnostic('COM10', 'VAULT', 'ERASE 1')).rejects.toThrow(/nonce/i);

    const diagNonce = await mintCanonicalOperationNonce('nor_write', 'COM10', 'pico_diag', 'BOOTSEL');
    const bootselDiag = await executePicoDiagnostic('COM10', 'BOOTSEL', null, diagNonce);
    expect(bootselDiag.success).toBe(true);

    const pinRes = await executePicoDiagnostic('COM10', 'PINCHECK', null);
    expect(pinRes.success).toBe(true);
    const vaultRes = await executePicoDiagnostic('COM10', 'VAULT', 'VERIFY 1');
    expect(vaultRes.success).toBe(true);
    const eepromRes = await executePicoDiagnostic('COM10', 'EEPROM', 'READ 0x00 4');
    expect(eepromRes.success).toBe(true);
  });

  it('requires canonical bootsel_reboot nonces on triggerPicoBootselReboot and blocks SC0 injection', async () => {
    await expect(triggerPicoBootselReboot('COM10')).rejects.toThrow(/nonce/i);
    const nonceId = await mintCanonicalOperationNonce(
      'nor_write',
      'COM10',
      'bootsel_reboot',
      'COM10',
    );
    const rebootMsg = await triggerPicoBootselReboot('COM10 (Raspberry Pi Pico)', nonceId);
    expect(rebootMsg).toContain('BOOTSEL');

    await expect(setPicoBreakinMode('COM10 (Raspberry Pi Pico)', 2)).rejects.toThrow(/nonce/i);
    const breakinNonce = await mintCanonicalOperationNonce(
      'ram_probe',
      'COM10',
      'breakin_mode',
      'mode=2',
    );
    const breakinStatus = await setPicoBreakinMode('COM10 (Raspberry Pi Pico)', 2, breakinNonce);
    expect(breakinStatus.breakin_mode).toBe(2);

    await expect(startGdbBridge('127.0.0.1:3333', 'COM10')).rejects.toThrow(/nonce/i);
    const gdbNonce = await mintCanonicalOperationNonce(
      'ram_probe',
      'COM10',
      'gdb_bridge',
      '127.0.0.1:3333',
    );
    const gdbStatus = await startGdbBridge('127.0.0.1:3333', 'COM10 (Raspberry Pi Pico)', gdbNonce);
    expect(gdbStatus.running).toBe(true);

    await expect(startSc0Bridge('COM10', 115200, 'JIG\r\nBOOTSEL')).rejects.toThrow(/bootMode/i);
    await expect(startSc0Bridge('COM10', 115200, 'UNKNOWN_MODE')).rejects.toThrow(/bootMode/i);
    await expect(startSc0Bridge('COM10', 115200, 'jig:350')).rejects.toThrow(/nonce/i);

    const sc0Nonce = await mintCanonicalOperationNonce(
      'ram_probe',
      'COM10',
      'sc0_bridge',
      '115200:JIG:350',
    );
    const started = await startSc0Bridge('COM10 (Raspberry Pi Pico)', 115200, 'jig:350', sc0Nonce);
    expect(started.running).toBe(true);
    expect(started.boot_mode).toBe('JIG:350');

    await expect(sendSc0BridgeInput('text', '~~~\r\nBOOTSEL\r\n')).rejects.toThrow(/~~~/);
    await expect(
      handleMockCommand('pico_send_bridge_input', {
        inputMode: 'hex',
        payload: '7E7E7E0D0A',
      }),
    ).rejects.toThrow(/~~~/);

    await sendSc0BridgeInput('text', '~~');
    await sendSc0BridgeInput('text', '~');
    await expect(sendSc0BridgeInput('text', 'BOOTSEL\r')).rejects.toThrow(/escape|~~~|encerrada/i);

    const exactNonce = computeCanonicalNonceDigest('bootsel_reboot', 'COM10');
    expect(exactNonce).toHaveLength(64);
  });

  it('caps appendPicoSessionSerialLog strictly at cap without off-by-one overflow', () => {
    const base = picoSessionReducer(undefined, { type: '@@init' });
    const makeEntry = (idx: number) => ({
      id: `log-${idx}`,
      timestamp: '00:00:00',
      level: 'rx' as const,
      source: 'PICO' as const,
      message: `line-${idx}`,
    });
    const after4 = [1, 2, 3, 4].reduce(
      (state, idx) =>
        picoSessionReducer(state, appendPicoSessionSerialLog({ entry: makeEntry(idx), cap: 3 })),
      base,
    );
    expect(after4.serialLogs.map(item => item.id)).toEqual(['log-2', 'log-3', 'log-4']);

    const afterZeroCap = picoSessionReducer(
      after4,
      appendPicoSessionSerialLog({ entry: makeEntry(99), cap: 0 }),
    );
    expect(afterZeroCap.serialLogs).toHaveLength(0);
  });
});
