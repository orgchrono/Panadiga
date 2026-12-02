package com.panasonic.diga.engineering

import android.Manifest
import android.bluetooth.BluetoothManager
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.core.content.ContextCompat
import org.json.JSONObject
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * Native Android Hardware Bridge exposed to the WebView (`window.__PANADIGA_ANDROID_BRIDGE__`).
 * Delegates command policy, cryptographic nonce validation, USB OTG CDC-ACM transport,
 * and BLE Nordic UART Service (NUS) transport to dedicated single-purpose collaborators.
 */
class AndroidPicoBridge(
    private val activity: TauriActivity,
    webView: WebView
) {
    private val ioLock = Any()
    private val nonceStore = AndroidPicoNonceStore()
    private val usbTransport = AndroidPicoUsbTransport(activity, ioLock)
    private val bleTransport = AndroidPicoBleTransport(activity, webView, ioLock, ::requestPermissions)

    private fun blockedJson(reason: String): String =
        JSONObject().put("ok", false).put("output", "BLOCKED (E05): $reason").toString()

    @JavascriptInterface
    fun issueOperationNonce(opKind: String, target: String, domain: String, payload: String): String =
        nonceStore.issueOperationNonceJson(opKind, target, domain, payload)

    @JavascriptInterface
    fun isAvailable(): Boolean = true

    @JavascriptInterface
    fun getCapabilitiesJson(): String {
        val btMgr = activity.getSystemService(Context.BLUETOOTH_SERVICE) as? BluetoothManager
        val btAdapter = btMgr?.adapter
        val obj = JSONObject()
        obj.put("platform", "android")
        obj.put("usbHostSupported", activity.packageManager.hasSystemFeature(PackageManager.FEATURE_USB_HOST))
        obj.put("bleSupported", activity.packageManager.hasSystemFeature(PackageManager.FEATURE_BLUETOOTH_LE))
        obj.put("bluetoothEnabled", btAdapter?.isEnabled == true)
        return obj.toString()
    }

    @JavascriptInterface
    fun requestPermissions(): Boolean {
        val needed = mutableListOf<String>()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            needed += Manifest.permission.BLUETOOTH_SCAN
            needed += Manifest.permission.BLUETOOTH_CONNECT
        } else {
            needed += Manifest.permission.ACCESS_FINE_LOCATION
        }
        val missing = needed.filter {
            ContextCompat.checkSelfPermission(activity, it) != PackageManager.PERMISSION_GRANTED
        }
        if (missing.isEmpty()) return true
        val latch = CountDownLatch(1)
        var granted = false
        activity.runOnUiThread {
            activity.requestPermissions(missing.toTypedArray()) { ok ->
                granted = ok == true
                latch.countDown()
            }
        }
        latch.await(15, TimeUnit.SECONDS)
        return granted
    }

    @JavascriptInterface
    fun listUsbOtgDevicesJson(): String = usbTransport.listDevicesJson()

    @JavascriptInterface
    fun connectUsbOtg(targetDeviceName: String): String = usbTransport.connect(targetDeviceName)

    @JavascriptInterface
    fun disconnectUsbOtg() = usbTransport.disconnect()

    @JavascriptInterface
    fun sendUsbOtgCommand(command: String, timeoutMs: Int): String =
        nonceStore.authorizeCommandOrError(command, null, "android_otg")?.let(::blockedJson)
            ?: usbTransport.executeTransfer(command, timeoutMs)

    @JavascriptInterface
    fun sendUsbOtgCommandAuthorized(command: String, timeoutMs: Int, nonceId: String): String =
        nonceStore.authorizeCommandOrError(command, nonceId, "android_otg")?.let(::blockedJson)
            ?: usbTransport.executeTransfer(command, timeoutMs)

    @JavascriptInterface
    fun connectBleNus(timeoutMs: Int): String = bleTransport.connect(timeoutMs)

    @JavascriptInterface
    fun sendBleCommand(command: String, timeoutMs: Int): String =
        nonceStore.authorizeCommandOrError(command, null, "android_ble")?.let(::blockedJson)
            ?: bleTransport.executeTransfer(command, timeoutMs)

    @JavascriptInterface
    fun sendBleCommandAuthorized(command: String, timeoutMs: Int, nonceId: String): String =
        nonceStore.authorizeCommandOrError(command, nonceId, "android_ble")?.let(::blockedJson)
            ?: bleTransport.executeTransfer(command, timeoutMs)

    @JavascriptInterface
    fun disconnectBleNus() = bleTransport.disconnect()
}
