/**
 * @file bleService.ts
 * @brief Bluetooth Low Energy (BLE) Nordic UART Service (NUS) Client.
 */

import { translate } from '@/i18n/useTranslation';
import { guardPicoClientCommand } from './picoClientGuard';
import {
  connectAndroidBleNus,
  disconnectAndroidBleNus,
  getAndroidCapabilities,
  isAndroidNativeBridgeAvailable,
  sendAndroidBleCommand,
} from './androidBridge';
import {
  BLE_ANDROID_CONNECT_TIMEOUT_MS,
  BLE_CMD_TIMEOUT_MS,
  BLE_MIN_TIMEOUT_MS,
  NUS_RX_CHARACTERISTIC_UUID,
  NUS_SERVICE_UUID,
  NUS_TX_CHARACTERISTIC_UUID,
  isBleReplyComplete,
  splitGattChunks,
  type BleActiveSession,
  type BleDataCallback,
  type BleDeviceInfo,
  type BleUartClient,
} from './bleGattCodec';
import { connectWebBluetoothGatt, writeWebBluetoothCommand } from './bleGattTransport';
import { createBleReplyWaiter, createSerializedBleReplyQueue } from './bleReplyWaiter';
import { resolveBluetoothNavigator, subscribeWindowEvent } from './hostBridge';

export {
  NUS_RX_CHARACTERISTIC_UUID,
  NUS_SERVICE_UUID,
  NUS_TX_CHARACTERISTIC_UUID,
  isBleReplyComplete,
  splitGattChunks,
  type BleDataCallback,
  type BleDeviceInfo,
  type BleUartClient,
};

/**
 * Closed factory encapsulating Web Bluetooth & Android BLE NUS transport state
 * via closure-private `let` bindings (no OOP classes or shared module globals).
 */
export function createBleUartService(): BleUartClient {
  const receiveCallbacks = new Set<BleDataCallback>();
  const enqueueBleOperation = createSerializedBleReplyQueue();
  let activeSession: BleActiveSession | null = null;
  let sessionAbortController: AbortController | null = null;

  const emitChunk = (chunk: string): void => {
    receiveCallbacks.forEach((cb) => cb(chunk));
  };

  const handleAndroidRxEvent = (event: Event): void => {
    if (!(event instanceof CustomEvent)) {
      return;
    }
    const detail: unknown = event.detail;
    if (typeof detail === 'string') {
      emitChunk(detail);
    }
  };

  const setSession = (patch: Partial<BleActiveSession>): void => {
    activeSession = {
      device: null,
      server: null,
      rxCharacteristic: null,
      txCharacteristic: null,
      androidNativeConnected: false,
      unsubAndroidRx: null,
      onDisconnected: null,
      onCharacteristicChanged: null,
      ...patch,
    };
  };

  const cleanup = (): void => {
    sessionAbortController?.abort();
    sessionAbortController = null;
    const current = activeSession;
    current?.unsubAndroidRx?.();
    if (current?.device && current.onDisconnected) {
      current.device.removeEventListener('gattserverdisconnected', current.onDisconnected);
    }
    if (current?.txCharacteristic && current.onCharacteristicChanged) {
      current.txCharacteristic.removeEventListener(
        'characteristicvaluechanged',
        current.onCharacteristicChanged,
      );
    }
    activeSession = null;
  };

  const isSupported = (): boolean => {
    if (isAndroidNativeBridgeAvailable()) {
      return Boolean(getAndroidCapabilities()?.bleSupported);
    }
    return resolveBluetoothNavigator() !== null;
  };

  const isConnected = (): boolean =>
    Boolean(activeSession?.androidNativeConnected || activeSession?.server?.connected);

  const onReceive = (callback: BleDataCallback): (() => void) => {
    receiveCallbacks.add(callback);
    return () => {
      receiveCallbacks.delete(callback);
    };
  };

  const connect = async (): Promise<BleDeviceInfo> => {
    if (isAndroidNativeBridgeAvailable()) {
      cleanup();
      sessionAbortController = new AbortController();
      const unsubAndroidRx = subscribeWindowEvent('panadiga-ble-rx', handleAndroidRxEvent);
      const res = connectAndroidBleNus(BLE_ANDROID_CONNECT_TIMEOUT_MS);
      if (!res.connected) {
        unsubAndroidRx();
        cleanup();
        throw new Error(res.message || translate('errors.ble.androidConnectFailed'));
      }
      setSession({ androidNativeConnected: true, unsubAndroidRx });
      return {
        id: res.deviceName || 'ANDROID-BLE-PICO-W',
        name: res.deviceName || translate('pico.ble.androidDefaultName'),
        connected: true,
      };
    }

    cleanup();
    sessionAbortController = new AbortController();
    const { session, info } = await connectWebBluetoothGatt(
      emitChunk,
      () => cleanup(),
      (patch) => setSession(patch),
      cleanup,
    );
    setSession(session);
    return info;
  };

  const sendRaw = async (cleanCmd: string, nonceId?: string): Promise<void> => {
    if (activeSession?.androidNativeConnected && isAndroidNativeBridgeAvailable()) {
      const res = sendAndroidBleCommand(cleanCmd, BLE_CMD_TIMEOUT_MS, nonceId);
      if (!res.ok) {
        throw new Error(res.output || translate('errors.ble.gattSendFailed'));
      }
      return;
    }

    await writeWebBluetoothCommand(activeSession, cleanCmd);
  };

  const send = async (message: string, nonceId?: string): Promise<void> => {
    const guarded = guardPicoClientCommand(message);
    if (!guarded.ok) {
      throw new Error(guarded.errorMessage);
    }
    return enqueueBleOperation(() => sendRaw(guarded.command, nonceId));
  };

  const sendAndAwaitReply = async (
    command: string,
    timeoutMs = BLE_CMD_TIMEOUT_MS,
    nonceId?: string,
  ): Promise<string> => {
    const guarded = guardPicoClientCommand(command);
    if (!guarded.ok) {
      throw new Error(guarded.errorMessage);
    }
    const cleanCmd = guarded.command;

    return enqueueBleOperation(async () => {
      if (activeSession?.androidNativeConnected && isAndroidNativeBridgeAvailable()) {
        const res = sendAndroidBleCommand(cleanCmd, timeoutMs, nonceId);
        if (!res.ok) {
          throw new Error(res.output || translate('errors.ble.gattReplyFailed'));
        }
        return res.output;
      }

      return createBleReplyWaiter(
        onReceive,
        (cmd) => sendRaw(cmd, nonceId),
        cleanCmd,
        Math.max(BLE_MIN_TIMEOUT_MS, timeoutMs),
        sessionAbortController?.signal,
      );
    });
  };

  const disconnect = (): void => {
    if (activeSession?.androidNativeConnected) {
      disconnectAndroidBleNus();
    }
    if (activeSession?.server?.connected) {
      activeSession.server.disconnect();
    }
    cleanup();
  };

  return Object.freeze({
    isSupported,
    isConnected,
    connect,
    send,
    sendAndAwaitReply,
    onReceive,
    disconnect,
  });
}

export const bleService = createBleUartService();
