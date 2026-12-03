import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { DEFAULT_IR_PICO_GPIO } from '@/constants';
import type { IrPreparedSignal } from '@/models/ir';
import {
  installAndroidNativeTestBridge,
  installDefaultAndroidNativeTestBridge,
} from '@/test/mocks/testHostBridges';
import { bleService } from './bleService';
import * as irIpc from './irIpc';
import { dispatchIrSignal } from './irTransportService';

const CARRIER_HZ = 37_000;
const PULSE_ON_US = 3_500;
const PULSE_OFF_US = 1_750;
const DIGA_DEVICE_ID = 0xb0;
const TEST_OBC = 0x3d;

const SAMPLE_PREPARED: IrPreparedSignal = {
  carrier_hz: CARRIER_HZ,
  pattern_us: [PULSE_ON_US, PULSE_OFF_US],
  encoded_pattern: [PULSE_ON_US, PULSE_OFF_US],
  sysfs_payload: '3500 1750',
  expects_cycles_in_sysfs: false,
  recommended_unit: 'MICROSECONDS',
  effective_unit: 'MICROSECONDS',
  wire_hex: '40040100B0003D8D',
  pronto_hex: '0000 0070 0000 0001 0080 0040',
};

const dispatchPicoIr = (transport: 'PICO_USB_OTG' | 'PICO_BLE') =>
  dispatchIrSignal({
    protocol: 'KASEIKYO',
    device: DIGA_DEVICE_ID,
    subdevice: 0,
    obc: TEST_OBC,
    respectRemoteMode: false,
    remoteUnit: 1,
    transport,
    picoGpioPin: DEFAULT_IR_PICO_GPIO,
    unitOverride: 'AUTO',
    repeatCount: 1,
  });

describe('irTransportService fail-closed OTG and BLE guards', () => {
  beforeEach(() => {
    vi.spyOn(irIpc, 'irPrepareTransmission').mockResolvedValue(SAMPLE_PREPARED);
  });

  afterEach(() => {
    bleService.disconnect();
    installAndroidNativeTestBridge(undefined);
    vi.restoreAllMocks();
  });

  it('fails closed on PICO_USB_OTG when bridge connection reports connected=false without sending IRTX', async () => {
    const connectUsbOtg = vi.fn(() => JSON.stringify({ connected: false, message: 'OTG busy' }));
    const sendUsbOtgCommand = vi.fn(() => JSON.stringify({ ok: true, output: 'IRTX: OK' }));
    installDefaultAndroidNativeTestBridge({ connectUsbOtg, sendUsbOtgCommand });

    const outcome = await dispatchPicoIr('PICO_USB_OTG');

    expect(outcome.ok).toBe(false);
    expect(outcome.error).toContain('OTG busy');
    expect(sendUsbOtgCommand).not.toHaveBeenCalled();
  });

  it('skips redundant connectBleNus when bleService is already connected and fails closed when disconnected', async () => {
    const connectBleNus = vi.fn(() => JSON.stringify({ connected: false, message: 'BLE offline' }));
    const sendBleCommand = vi.fn(() => JSON.stringify({ ok: true, output: 'IRTX: OK' }));
    installDefaultAndroidNativeTestBridge({ connectBleNus, sendBleCommand });

    const offline = await dispatchPicoIr('PICO_BLE');
    expect(offline.ok).toBe(false);
    expect(offline.error).toContain('BLE offline');
    expect(sendBleCommand).not.toHaveBeenCalled();

    connectBleNus.mockReturnValue(
      JSON.stringify({ connected: true, deviceName: 'Panadiga-PicoW', message: 'Connected' }),
    );
    await bleService.connect();
    expect(bleService.isConnected()).toBe(true);
    connectBleNus.mockClear();

    const online = await dispatchPicoIr('PICO_BLE');
    expect(online.ok).toBe(true);
    expect(connectBleNus).not.toHaveBeenCalled();
    expect(sendBleCommand).toHaveBeenCalledTimes(1);
  });
});
