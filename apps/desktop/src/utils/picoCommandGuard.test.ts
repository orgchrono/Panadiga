import { describe, expect, it } from 'vitest';
import { sendAndroidBleCommand, sendAndroidUsbOtgCommand } from '@/services/androidBridge';
import { bleService } from '@/services/bleService';
import {
  interactivePicoCommandRequiresNonce,
  validateInteractivePicoCommandClient,
} from './picoCommandGuard';
import {
  encodeSc0BridgePayloadPreview,
  scanSc0BridgeChunkForEscapeTail,
} from './sc0BridgeGuard';

describe('picoCommandGuard span overlap, tunnel decoding & transport wrappers', () => {
  it('blocks multi-byte spans overlapping lethal AM34 MMIO registers', () => {
    const narrowOverlap = validateInteractivePicoCommandClient('FAST_READ 0xC0001008 8');
    expect(narrowOverlap).toEqual({ ok: false, reason: 'lethal_mmio', head: 'FAST_READ' });

    const pageOverlap = validateInteractivePicoCommandClient('FAST_READ 0xC0000000 0x2000');
    expect(pageOverlap).toEqual({ ok: false, reason: 'lethal_mmio', head: 'FAST_READ' });

    const largeDump = validateInteractivePicoCommandClient('DUMP 0xC0000000 0x10000');
    expect(largeDump).toEqual({ ok: false, reason: 'lethal_mmio', head: 'DUMP' });

    const wrapSpace = validateInteractivePicoCommandClient('FAST_READ 0xFFFFFFFC 16');
    expect(wrapSpace).toEqual({ ok: false, reason: 'lethal_mmio', head: 'FAST_READ' });
  });

  it('handles LOW: prefix in UARTSEND and still catches IPL SA0..SA10 write smuggling', () => {
    expect(validateInteractivePicoCommandClient('UARTSEND LOW: ?')).toEqual({
      ok: true,
      command: 'UARTSEND LOW: ?',
    });
    expect(validateInteractivePicoCommandClient('UARTSEND LOW: W 80000000 00')).toEqual({
      ok: false,
      reason: 'ipl_ro',
      head: 'UARTSEND',
    });
  });

  it('rejects lethal/IPL commands inside androidBridge and bleService before native/GATT dispatch', async () => {
    const otgRes = sendAndroidUsbOtgCommand('FAST_READ 0xC0001008 8');
    expect(otgRes.ok).toBe(false);
    expect(otgRes.output).toMatch(/0xC000100C|0xDC0F0000/);

    const bleBridgeRes = sendAndroidBleCommand('FAST_WRITE 843F0000 AA');
    expect(bleBridgeRes.ok).toBe(false);
    expect(bleBridgeRes.output).toMatch(/CONFIRM_UPPER_NOR/);

    await expect(bleService.send('DUMP 0xC0000000 0x10000')).rejects.toThrow(/0xC000100C|0xDC0F0000/);
    await expect(bleService.sendAndAwaitReply('SECTOR PATCH 84000000 AA BB CONFIRM_UPPER_NOR')).rejects.toThrow(/SA0\.\.SA10|E05/);
  });

  it('keeps read-only MD/DM/DUMP/$m nonce-free while blocking $M/RAW:M/SA0 IPL bypasses (A-06)', () => {
    for (const roCmd of [
      'UARTSEND MD 80000000',
      'UARTSEND DM 80000000',
      'UARTSEND DUMP 80000000',
      'PANARSP MEM:807F0000,4',
      'UARTSEND $m80000000,4#b4',
      'UARTTXHEX 246D38303030303030302C34236234',
    ]) {
      const res = validateInteractivePicoCommandClient(roCmd);
      expect(res, `expected RO allowed for '${roCmd}'`).toEqual({ ok: true, command: roCmd });
      expect(interactivePicoCommandRequiresNonce(roCmd)).toBe(false);
    }

    for (const badIpl of [
      'UARTSEND $M80000000,4:AA#00',
      'UARTTXHEX 244D38303030303030302C343A4141233030',
      'PANARSP RAW:M80000000,4:11',
      'FAST_WRITE SA0 00 CONFIRM_UPPER_NOR',
      'PANARSP JEDEC_ERASE:80000000',
    ]) {
      expect(validateInteractivePicoCommandClient(badIpl)).toEqual(
        expect.objectContaining({ ok: false, reason: 'ipl_ro' }),
      );
    }

    const fastWritePayload8000 = validateInteractivePicoCommandClient(
      'FAST_WRITE 807F0000 8000 CONFIRM_UPPER_NOR',
    );
    expect(fastWritePayload8000).toEqual({
      ok: true,
      command: 'FAST_WRITE 807F0000 8000 CONFIRM_UPPER_NOR',
    });
    expect(
      interactivePicoCommandRequiresNonce('FAST_WRITE 807F0000 8000 CONFIRM_UPPER_NOR'),
    ).toBe(true);

    const writememTunnel8000 = validateInteractivePicoCommandClient(
      'UARTSEND WRITEMEM 807F0000 8000',
    );
    expect(writememTunnel8000).toEqual({
      ok: true,
      command: 'UARTSEND WRITEMEM 807F0000 8000',
    });
    expect(interactivePicoCommandRequiresNonce('UARTSEND WRITEMEM 807F0000 8000')).toBe(true);

    const s1 = scanSc0BridgeChunkForEscapeTail(0, '~~');
    expect(s1).toEqual({ nextTildes: 2, sawEscape: false, hasEscapeTail: false });
    const s2 = scanSc0BridgeChunkForEscapeTail(s1.nextTildes, '~BOOTSEL\r');
    expect(s2.hasEscapeTail).toBe(true);
    const s3 = scanSc0BridgeChunkForEscapeTail(s1.nextTildes, '~');
    expect(s3).toEqual({ nextTildes: 0, sawEscape: true, hasEscapeTail: false });
    expect(encodeSc0BridgePayloadPreview('rsp', 'm80000000,4')).toBe('$m80000000,4#55');
  });

  it('closes unquoted WAITTX, PANARSP HEX, DIAGWATCH directives, and sensitive nonce verbs', () => {
    expect(
      validateInteractivePicoCommandClient('WAITTX 5000 NORMAL READY 522043303030313030450D'),
    ).toEqual({ ok: false, reason: 'lethal_mmio', head: 'WAITTX' });
    expect(validateInteractivePicoCommandClient('WAITTX 5000 NORMAL READY ZZZZ')).toEqual({
      ok: false,
      reason: 'ascii',
      head: 'WAITTX',
    });
    expect(validateInteractivePicoCommandClient('UARTTXHEX NOT_HEX')).toEqual({
      ok: false,
      reason: 'ascii',
      head: 'UARTTXHEX',
    });
    expect(validateInteractivePicoCommandClient('PANARSP HEX:ZZZZ')).toEqual({
      ok: false,
      reason: 'ascii',
      head: 'PANARSP',
    });
    expect(
      validateInteractivePicoCommandClient('PANARSP HEX:244D38303030303030302C343A4141233030'),
    ).toEqual({ ok: false, reason: 'ipl_ro', head: 'PANARSP' });
    expect(
      validateInteractivePicoCommandClient('DIAGWATCH 25000 JIG:2500 READ:847F0000,20 RELEASE'),
    ).toEqual({
      ok: true,
      command: 'DIAGWATCH 25000 JIG:2500 READ:847F0000,20 RELEASE',
    });
    expect(interactivePicoCommandRequiresNonce('DIAGWATCH 25000 JIG:2500 READ:847F0000,20 RELEASE')).toBe(
      false,
    );
    expect(
      validateInteractivePicoCommandClient('DIAGWATCH 25000 JIG:2500 WRITE:80000000,11'),
    ).toEqual({ ok: false, reason: 'ipl_ro', head: 'DIAGWATCH' });

    const sensitive = [
      'DIAGWATCH 25000 JIG:2500 WRITE:847F0000,11',
      'DIAGWATCH 25000 NORMAL FORMAT',
      'DIAGWATCH 25000 NORMAL JUMP:50400000',
      'PANARSP HEX:4E4F52554E4C4F434B',
      'PANARSP NORUNLOCK',
      'BLACKBOX CLEAR',
      'BLACKBOX SNAP',
      'PROBE_CFG',
      'GDB',
      'BRIDGE 115200 PASSIVE',
      'BREAK_IN 2',
      'BOOT_PROFILE',
      'RESET',
      'JIGPIN LOW',
      'ENGAGE',
    ];
    sensitive.forEach((cmd) => {
      expect(interactivePicoCommandRequiresNonce(cmd)).toBe(true);
    });
    expect(interactivePicoCommandRequiresNonce('BLACKBOX STATUS')).toBe(false);
    expect(interactivePicoCommandRequiresNonce('JIGPIN HIZ')).toBe(false);
  });

  it('matches Rust/Kotlin parity for CS0 alias mirrors, straddles, and PROG/MEMSET/BURN/P verbs', () => {
    for (const blocked of [
      'FAST_WRITE 80800000 04 CONFIRM_UPPER_NOR',
      'FAST_WRITE 84800000 04 CONFIRM_UPPER_NOR',
      'FAST_WRITE 807FFFF0 20 CONFIRM_UPPER_NOR',
      'UARTSEND $M8003FFF0,20:AABB',
      'UARTSEND $M807FFFF0,20:AABB',
      'UARTSEND PROG 80000000',
      'UARTSEND MEMSET 80000000 10',
      'UARTSEND BURN 84000000',
      'UARTSEND P 80000000',
    ]) {
      expect(validateInteractivePicoCommandClient(blocked)).toMatchObject({
        ok: false,
        reason: 'ipl_ro',
      });
      expect(interactivePicoCommandRequiresNonce(blocked)).toBe(true);
    }
    expect(validateInteractivePicoCommandClient('UARTSEND $M807FFFFF,1:FF').ok).toBe(true);
    expect(validateInteractivePicoCommandClient('UARTSEND P 847F0000').ok).toBe(true);
  });
});
