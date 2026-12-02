/**
 * Android Native Hardware Bridge Client (USB-C OTG CDC-ACM + Bluetooth LE NUS)
 * Wraps `window.__PANADIGA_ANDROID_BRIDGE__` via `resolveAndroidNativeBridge()` + strict guards.
 */

import { translate, type TranslationKey } from '@/i18n/useTranslation';
import { isRecord, safeParseJson } from '@/utils/typeGuards';
import { resolveAndroidNativeBridge } from './hostBridge';
import { guardPicoClientCommand } from './picoClientGuard';

const DEFAULT_USB_TIMEOUT_MS = 3000;
const DEFAULT_BLE_CONNECT_TIMEOUT_MS = 10000;
const DEFAULT_BLE_CMD_TIMEOUT_MS = 4000;

export interface AndroidBridgeCapabilities {
  platform: 'android';
  usbHostSupported: boolean;
  bleSupported: boolean;
  bluetoothEnabled: boolean;
}

export interface AndroidUsbDeviceInfo {
  deviceName: string;
  vendorId: number;
  productId: number;
  productName: string;
  isRaspberryPi: boolean;
  isBootsel: boolean;
}

export interface AndroidBridgeConnectResult {
  connected: boolean;
  deviceName?: string;
  message: string;
}

export interface AndroidBridgeCommandResult {
  ok: boolean;
  output: string;
}

interface AndroidNativeNonceResponse {
  ok: boolean;
  nonceId?: string;
}

function isAndroidNativeNonceResponse(value: unknown): value is AndroidNativeNonceResponse {
  return (
    isRecord(value) &&
    typeof value.ok === 'boolean' &&
    (value.nonceId === undefined || typeof value.nonceId === 'string')
  );
}

function isAndroidBridgeCapabilities(value: unknown): value is AndroidBridgeCapabilities {
  return (
    isRecord(value) &&
    value.platform === 'android' &&
    typeof value.usbHostSupported === 'boolean' &&
    typeof value.bleSupported === 'boolean' &&
    typeof value.bluetoothEnabled === 'boolean'
  );
}

function isAndroidUsbDeviceInfo(value: unknown): value is AndroidUsbDeviceInfo {
  return (
    isRecord(value) &&
    typeof value.deviceName === 'string' &&
    typeof value.vendorId === 'number' &&
    typeof value.productId === 'number' &&
    typeof value.productName === 'string' &&
    typeof value.isRaspberryPi === 'boolean' &&
    typeof value.isBootsel === 'boolean'
  );
}

function isAndroidUsbDeviceList(value: unknown): value is AndroidUsbDeviceInfo[] {
  return Array.isArray(value) && value.every(isAndroidUsbDeviceInfo);
}

function isAndroidBridgeConnectResult(value: unknown): value is AndroidBridgeConnectResult {
  return (
    isRecord(value) &&
    typeof value.connected === 'boolean' &&
    typeof value.message === 'string' &&
    (value.deviceName === undefined || typeof value.deviceName === 'string')
  );
}

function isAndroidBridgeCommandResult(value: unknown): value is AndroidBridgeCommandResult {
  return isRecord(value) && typeof value.ok === 'boolean' && typeof value.output === 'string';
}

export function isAndroidNativeBridgeAvailable(): boolean {
  return resolveAndroidNativeBridge()?.isAvailable() ?? false;
}

export function getAndroidCapabilities(): AndroidBridgeCapabilities | null {
  const bridge = resolveAndroidNativeBridge();
  if (!bridge) return null;
  return safeParseJson<AndroidBridgeCapabilities | null>(
    bridge.getCapabilitiesJson(),
    (value): value is AndroidBridgeCapabilities | null => isAndroidBridgeCapabilities(value),
    null,
  );
}

export function listAndroidUsbOtgDevices(): AndroidUsbDeviceInfo[] {
  const bridge = resolveAndroidNativeBridge();
  if (!bridge) return [];
  return safeParseJson(bridge.listUsbOtgDevicesJson(), isAndroidUsbDeviceList, []);
}

export function connectAndroidUsbOtg(deviceName = ''): AndroidBridgeConnectResult {
  const bridge = resolveAndroidNativeBridge();
  if (!bridge) {
    return { connected: false, message: translate('errors.androidBridge.usbOtgDesktopOnly') };
  }
  return safeParseJson(bridge.connectUsbOtg(deviceName), isAndroidBridgeConnectResult, {
    connected: false,
    message: translate('errors.androidBridge.usbOtgInvalidConnectJson'),
  });
}

function dispatchGuardedAndroidCommand(
  command: string,
  unavailableKey: TranslationKey,
  invalidJsonKey: TranslationKey,
  invoke: (bridge: NonNullable<ReturnType<typeof resolveAndroidNativeBridge>>, guardedCommand: string) => string,
): AndroidBridgeCommandResult {
  const guarded = guardPicoClientCommand(command);
  if (!guarded.ok) {
    return { ok: false, output: guarded.errorMessage };
  }
  const bridge = resolveAndroidNativeBridge();
  if (!bridge) {
    return { ok: false, output: translate(unavailableKey) };
  }
  return safeParseJson(invoke(bridge, guarded.command), isAndroidBridgeCommandResult, {
    ok: false,
    output: translate(invalidJsonKey),
  });
}

export function requestAndroidNativeNonce(
  opKind: string,
  target: string,
  domain: string,
  payload: string,
): string | undefined {
  const bridge = resolveAndroidNativeBridge();
  if (!bridge?.issueOperationNonce) {
    return undefined;
  }
  const parsed = safeParseJson(
    bridge.issueOperationNonce(opKind, target, domain, payload),
    isAndroidNativeNonceResponse,
    { ok: false },
  );
  return parsed.ok && parsed.nonceId ? parsed.nonceId : undefined;
}

export function sendAndroidUsbOtgCommand(
  command: string,
  timeoutMs = DEFAULT_USB_TIMEOUT_MS,
  nonceId?: string,
): AndroidBridgeCommandResult {
  return dispatchGuardedAndroidCommand(
    command,
    'errors.androidBridge.usbOtgUnavailable',
    'errors.androidBridge.usbOtgInvalidCmdJson',
    (bridge, guardedCmd) =>
      nonceId && bridge.sendUsbOtgCommandAuthorized
        ? bridge.sendUsbOtgCommandAuthorized(guardedCmd, timeoutMs, nonceId)
        : bridge.sendUsbOtgCommand(guardedCmd, timeoutMs),
  );
}

export function disconnectAndroidUsbOtg(): void {
  resolveAndroidNativeBridge()?.disconnectUsbOtg();
}

export function connectAndroidBleNus(
  timeoutMs = DEFAULT_BLE_CONNECT_TIMEOUT_MS,
): AndroidBridgeConnectResult {
  const bridge = resolveAndroidNativeBridge();
  if (!bridge) {
    return { connected: false, message: translate('errors.androidBridge.bleDesktopOnly') };
  }
  return safeParseJson(bridge.connectBleNus(timeoutMs), isAndroidBridgeConnectResult, {
    connected: false,
    message: translate('errors.androidBridge.bleInvalidConnectJson'),
  });
}

export function sendAndroidBleCommand(
  command: string,
  timeoutMs = DEFAULT_BLE_CMD_TIMEOUT_MS,
  nonceId?: string,
): AndroidBridgeCommandResult {
  return dispatchGuardedAndroidCommand(
    command,
    'errors.androidBridge.bleUnavailable',
    'errors.androidBridge.bleInvalidCmdJson',
    (bridge, guardedCmd) =>
      nonceId && bridge.sendBleCommandAuthorized
        ? bridge.sendBleCommandAuthorized(guardedCmd, timeoutMs, nonceId)
        : bridge.sendBleCommand(guardedCmd, timeoutMs),
  );
}

export function disconnectAndroidBleNus(): void {
  resolveAndroidNativeBridge()?.disconnectBleNus();
}
