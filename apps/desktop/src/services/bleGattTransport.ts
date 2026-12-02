/**
 * @file services/bleGattTransport.ts
 * @brief Web Bluetooth GATT session connection and NUS RX/TX transport helpers.
 */

import { translate } from '@/i18n/useTranslation';
import { formatErrorMessage } from '@/utils/formatters';
import {
  BLE_GATT_CHUNK_BYTES,
  NUS_RX_CHARACTERISTIC_UUID,
  NUS_SERVICE_UUID,
  NUS_TX_CHARACTERISTIC_UUID,
  extractCharacteristicDataView,
  splitGattChunks,
  writeGattChunksSequential,
  type BleActiveSession,
  type BleDeviceInfo,
} from './bleGattCodec';
import { resolveBluetoothNavigator } from './hostBridge';

export async function connectWebBluetoothGatt(
  emitChunk: (chunk: string) => void,
  onDisconnected: () => void,
  setPendingDevice: (patch: Partial<BleActiveSession>) => void,
  cleanup: () => void,
): Promise<{ session: Partial<BleActiveSession>; info: BleDeviceInfo }> {
  const bluetooth = resolveBluetoothNavigator();
  if (!bluetooth) {
    throw new Error(translate('errors.ble.webBluetoothUnavailable'));
  }

  try {
    const device = await bluetooth.requestDevice({
      filters: [
        { namePrefix: 'Pico' },
        { namePrefix: 'Panadiga' },
        { services: [NUS_SERVICE_UUID] },
      ],
      optionalServices: [NUS_SERVICE_UUID],
    });

    device.addEventListener('gattserverdisconnected', onDisconnected);
    setPendingDevice({ device, onDisconnected });
    if (!device.gatt) {
      throw new Error(translate('errors.ble.gattUnavailable'));
    }

    const server = await device.gatt.connect();
    const service = await server.getPrimaryService(NUS_SERVICE_UUID);
    const rxCharacteristic = await service.getCharacteristic(NUS_RX_CHARACTERISTIC_UUID);
    const txCharacteristic = await service.getCharacteristic(NUS_TX_CHARACTERISTIC_UUID);

    const utf8StreamDecoder = new TextDecoder('utf-8');
    await txCharacteristic.startNotifications();
    const onCharacteristicChanged = (event: Event): void => {
      const value = extractCharacteristicDataView(event);
      if (value) {
        emitChunk(utf8StreamDecoder.decode(value, { stream: true }));
      }
    };
    txCharacteristic.addEventListener('characteristicvaluechanged', onCharacteristicChanged);

    return {
      session: {
        device,
        server,
        rxCharacteristic,
        txCharacteristic,
        onDisconnected,
        onCharacteristicChanged,
      },
      info: {
        id: device.id,
        name: device.name || translate('pico.ble.webDefaultName'),
        connected: true,
      },
    };
  } catch (err: unknown) {
    cleanup();
    throw new Error(translate('errors.ble.connectFailed', { reason: formatErrorMessage(err) }));
  }
}

export async function writeWebBluetoothCommand(
  session: BleActiveSession | null,
  cleanCmd: string,
): Promise<void> {
  if (!resolveBluetoothNavigator()) {
    throw new Error(translate('errors.ble.channelNotConnected'));
  }
  if (!session?.rxCharacteristic) {
    throw new Error(translate('errors.ble.channelUnavailableSend'));
  }
  const data = new TextEncoder().encode(`${cleanCmd}\r\n`);
  await writeGattChunksSequential(session.rxCharacteristic, splitGattChunks(data, BLE_GATT_CHUNK_BYTES));
}
