package com.panasonic.diga.engineering

import android.annotation.SuppressLint
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothGatt
import android.bluetooth.BluetoothGattCallback
import android.bluetooth.BluetoothGattCharacteristic
import android.bluetooth.BluetoothGattDescriptor
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothProfile
import android.bluetooth.le.ScanCallback
import android.bluetooth.le.ScanFilter
import android.bluetooth.le.ScanResult
import android.bluetooth.le.ScanSettings
import android.content.Context
import android.os.Build
import android.os.ParcelUuid
import android.os.SystemClock
import android.webkit.WebView
import org.json.JSONObject
import java.nio.charset.StandardCharsets
import java.util.UUID
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

private const val BLE_GATT_CHUNK_BYTES = 20
private const val BLE_GATT_WRITE_TIMEOUT_MS = 1500L
private const val MAX_BLE_RX_BUFFER_CHARS = AndroidPicoGuard.MAX_WIRE_RX_BUFFER_CHARS

private val NUS_SERVICE_UUID = UUID.fromString("6E400001-B5A3-F393-E0A9-E50E24DCCA9E")
private val NUS_RX_CHAR_UUID = UUID.fromString("6E400002-B5A3-F393-E0A9-E50E24DCCA9E")
private val NUS_TX_CHAR_UUID = UUID.fromString("6E400003-B5A3-F393-E0A9-E50E24DCCA9E")
private val CCCD_UUID = UUID.fromString("00002902-0000-1000-8000-00805F9B34FB")

/**
 * Android Bluetooth Low Energy Nordic UART Service (NUS) transport for Pico W / Pico 2 W.
 */
internal class AndroidPicoBleTransport(
    private val activity: TauriActivity,
    private val webView: WebView,
    private val ioLock: Any,
    private val requestPermissions: () -> Boolean
) {
    @Volatile
    private var bleGatt: BluetoothGatt? = null
    @Volatile
    private var bleRxChar: BluetoothGattCharacteristic? = null
    @Volatile
    private var bleConnectedReady: Boolean = false
    @Volatile
    private var pendingWriteLatch: CountDownLatch? = null
    @Volatile
    private var pendingWriteStatus: Int = BluetoothGatt.GATT_FAILURE
    private val bleRxBuffer = StringBuilder()

    @SuppressLint("MissingPermission")
    fun connect(timeoutMs: Int): String {
        val res = JSONObject()
        if (!requestPermissions()) {
            res.put("connected", false)
            res.put("message", "Permissões Bluetooth não concedidas pelo sistema Android.")
            return res.toString()
        }
        val btMgr = activity.getSystemService(Context.BLUETOOTH_SERVICE) as? BluetoothManager
        val adapter: BluetoothAdapter? = btMgr?.adapter
        val scanner = adapter?.bluetoothLeScanner
        if (adapter == null || !adapter.isEnabled || scanner == null) {
            res.put("connected", false)
            res.put("message", "Bluetooth desativado no dispositivo Android. Ative o Bluetooth e tente novamente.")
            return res.toString()
        }

        bleConnectedReady = false
        val scanLatch = CountDownLatch(1)
        var connectedOk = false
        var deviceLabel = "Panadiga-BLE-Pico"
        var failReason = "Nenhuma sonda Pico W/2W anunciando Nordic UART Service encontrada."

        val scanCb = object : ScanCallback() {
            override fun onScanResult(callbackType: Int, result: ScanResult) {
                val dev = result.device ?: return
                scanner.stopScan(this)
                deviceLabel = dev.name ?: dev.address
                if (dev.bondState != BluetoothDevice.BOND_BONDED) {
                    runCatching { dev.createBond() }
                    failReason = "Pareamento BLE obrigatório (E05): conclua o bonding Android com '$deviceLabel' antes de conectar."
                    scanLatch.countDown()
                    return
                }
                bleGatt?.close()
                bleGatt = dev.connectGatt(activity, false, object : BluetoothGattCallback() {
                    override fun onConnectionStateChange(gatt: BluetoothGatt, status: Int, newState: Int) {
                        if (newState == BluetoothProfile.STATE_CONNECTED) {
                            gatt.discoverServices()
                        } else if (newState == BluetoothProfile.STATE_DISCONNECTED) {
                            bleConnectedReady = false
                            pendingWriteStatus = BluetoothGatt.GATT_FAILURE
                            pendingWriteLatch?.countDown()
                            failReason = "Desconectado do GATT ($status)"
                            scanLatch.countDown()
                        }
                    }

                    override fun onServicesDiscovered(gatt: BluetoothGatt, status: Int) {
                        if (status != BluetoothGatt.GATT_SUCCESS) {
                            failReason = "Falha na descoberta de serviços GATT ($status)."
                            bleConnectedReady = false
                            scanLatch.countDown()
                            return
                        }
                        val svc = gatt.getService(NUS_SERVICE_UUID)
                        val rx = svc?.getCharacteristic(NUS_RX_CHAR_UUID)
                        val tx = svc?.getCharacteristic(NUS_TX_CHAR_UUID)
                        if (rx == null || tx == null) {
                            failReason = "Nordic UART Service ausente no periférico."
                            bleConnectedReady = false
                            scanLatch.countDown()
                            return
                        }
                        bleRxChar = rx
                        val notifyOk = gatt.setCharacteristicNotification(tx, true)
                        val desc = tx.getDescriptor(CCCD_UUID)
                        if (!notifyOk || desc == null) {
                            failReason = "Descritor CCCD 0x2902 ou notificação NUS ausente/recusada."
                            bleConnectedReady = false
                            scanLatch.countDown()
                            return
                        }
                        val descStarted = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                            gatt.writeDescriptor(
                                desc,
                                BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE
                            ) == android.bluetooth.BluetoothStatusCodes.SUCCESS
                        } else {
                            @Suppress("DEPRECATION")
                            desc.value = BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE
                            @Suppress("DEPRECATION")
                            gatt.writeDescriptor(desc)
                        }
                        if (!descStarted) {
                            failReason = "Falha ao gravar descritor CCCD NUS para habilitar notificações."
                            bleConnectedReady = false
                            scanLatch.countDown()
                        }
                    }

                    override fun onDescriptorWrite(
                        gatt: BluetoothGatt,
                        descriptor: BluetoothGattDescriptor,
                        status: Int
                    ) {
                        if (descriptor.uuid == CCCD_UUID) {
                            if (status == BluetoothGatt.GATT_SUCCESS) {
                                connectedOk = true
                                bleConnectedReady = true
                            } else {
                                failReason = "Falha na confirmação CCCD NUS (status=$status)."
                                bleConnectedReady = false
                            }
                            scanLatch.countDown()
                        }
                    }

                    override fun onCharacteristicWrite(
                        gatt: BluetoothGatt,
                        characteristic: BluetoothGattCharacteristic,
                        status: Int
                    ) {
                        pendingWriteStatus = status
                        pendingWriteLatch?.countDown()
                    }

                    @Deprecated("Used below API 33")
                    override fun onCharacteristicChanged(gatt: BluetoothGatt, characteristic: BluetoothGattCharacteristic) {
                        @Suppress("DEPRECATION")
                        val bytes = characteristic.value ?: return
                        handleIncomingBytes(bytes)
                    }

                    override fun onCharacteristicChanged(
                        gatt: BluetoothGatt,
                        characteristic: BluetoothGattCharacteristic,
                        value: ByteArray
                    ) {
                        handleIncomingBytes(value)
                    }
                })
            }

            override fun onScanFailed(errorCode: Int) {
                failReason = "Falha BLE Scan (código $errorCode)"
                scanLatch.countDown()
            }
        }

        val filters = listOf(ScanFilter.Builder().setServiceUuid(ParcelUuid(NUS_SERVICE_UUID)).build())
        val settings = ScanSettings.Builder().setScanMode(ScanSettings.SCAN_MODE_LOW_LATENCY).build()
        scanner.startScan(filters, settings, scanCb)
        val completed = scanLatch.await(timeoutMs.coerceIn(3000, 15000).toLong(), TimeUnit.MILLISECONDS)
        if (!completed) {
            scanner.stopScan(scanCb)
        }
        if (!connectedOk) {
            synchronized(ioLock) {
                bleConnectedReady = false
                bleGatt?.close()
                bleGatt = null
                bleRxChar = null
            }
        }
        res.put("connected", connectedOk)
        res.put("deviceName", deviceLabel)
        res.put("message", if (connectedOk) "BLE Nordic UART conectado: $deviceLabel" else failReason)
        return res.toString()
    }

    @SuppressLint("MissingPermission")
    fun executeTransfer(command: String, timeoutMs: Int): String {
        val outObj = JSONObject()
        synchronized(ioLock) {
            val gatt = bleGatt
            val rx = bleRxChar
            if (gatt == null || rx == null || !bleConnectedReady) {
                outObj.put("ok", false)
                outObj.put("output", "BLE NUS não conectado ou CCCD não confirmado.")
                return outObj.toString()
            }
            if (gatt.device.bondState != BluetoothDevice.BOND_BONDED) {
                outObj.put("ok", false)
                outObj.put("output", "BLOCKED (E05): Dispositivo BLE sem bonding ativo (${gatt.device.bondState}).")
                return outObj.toString()
            }
            return executeChunkedTransferWithIo(
                command = command,
                timeoutMs = timeoutMs,
                writeChunkAck = { chunk ->
                    val writeLatch = CountDownLatch(1)
                    pendingWriteStatus = BluetoothGatt.GATT_FAILURE
                    pendingWriteLatch = writeLatch
                    val writeOk = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                        gatt.writeCharacteristic(
                            rx,
                            chunk,
                            BluetoothGattCharacteristic.WRITE_TYPE_DEFAULT
                        ) == android.bluetooth.BluetoothStatusCodes.SUCCESS
                    } else {
                        @Suppress("DEPRECATION")
                        rx.value = chunk
                        @Suppress("DEPRECATION")
                        gatt.writeCharacteristic(rx)
                    }
                    if (!writeOk) {
                        pendingWriteLatch = null
                        Pair(false, BluetoothGatt.GATT_FAILURE)
                    } else {
                        val acked = writeLatch.await(BLE_GATT_WRITE_TIMEOUT_MS, TimeUnit.MILLISECONDS)
                        val status = if (acked) pendingWriteStatus else BluetoothGatt.GATT_FAILURE
                        pendingWriteLatch = null
                        Pair(true, status)
                    }
                },
                resetRx = { synchronized(bleRxBuffer) { bleRxBuffer.setLength(0) } },
                snapshotRx = { synchronized(bleRxBuffer) { bleRxBuffer.toString() } },
                clockMs = SystemClock::elapsedRealtime,
                sleepMs = Thread::sleep
            )
        }
    }

    @SuppressLint("MissingPermission")
    fun disconnect() {
        synchronized(ioLock) {
            bleConnectedReady = false
            pendingWriteStatus = BluetoothGatt.GATT_FAILURE
            pendingWriteLatch?.countDown()
            pendingWriteLatch = null
            bleGatt?.disconnect()
            bleGatt?.close()
            bleGatt = null
            bleRxChar = null
            synchronized(bleRxBuffer) { bleRxBuffer.setLength(0) }
        }
    }

    private fun handleIncomingBytes(bytes: ByteArray) {
        val text = String(bytes, StandardCharsets.UTF_8)
        synchronized(bleRxBuffer) {
            AndroidPicoGuard.appendBoundedRx(bleRxBuffer, text, MAX_BLE_RX_BUFFER_CHARS)
        }
        val escaped = JSONObject.quote(text)
        activity.runOnUiThread {
            webView.evaluateJavascript(
                "window.dispatchEvent(new CustomEvent('panadiga-ble-rx', { detail: $escaped }));",
                null
            )
        }
    }

    companion object {
        internal fun executeChunkedTransferWithIo(
            command: String,
            timeoutMs: Int,
            writeChunkAck: (ByteArray) -> Pair<Boolean, Int>,
            resetRx: () -> Unit,
            snapshotRx: () -> String,
            clockMs: () -> Long = SystemClock::elapsedRealtime,
            sleepMs: (Long) -> Unit = Thread::sleep
        ): String {
            val outObj = JSONObject()
            resetRx()
            val payload = (command.trim() + "\r\n").toByteArray(StandardCharsets.UTF_8)
            for (chunk in AndroidPicoGuard.chunkBlePayload(payload, BLE_GATT_CHUNK_BYTES)) {
                val (writeOk, ackStatus) = writeChunkAck(chunk)
                if (!writeOk) {
                    outObj.put("ok", false)
                    outObj.put("output", "Falha GATT writeCharacteristic no envio de '$command'.")
                    return outObj.toString()
                }
                if (ackStatus != BluetoothGatt.GATT_SUCCESS) {
                    outObj.put("ok", false)
                    outObj.put(
                        "output",
                        "Timeout ou falha ACK GATT writeCharacteristic (status=$ackStatus) em '$command'."
                    )
                    return outObj.toString()
                }
            }
            val deadline = clockMs() + timeoutMs.coerceIn(500, 125000)
            while (clockMs() < deadline) {
                val snap = snapshotRx()
                if (AndroidPicoGuard.isWireReplyComplete(snap)) {
                    break
                }
                sleepMs(60L)
            }
            val rawOutput = snapshotRx()
            val output = rawOutput.trim()
            if (output.isEmpty()) {
                outObj.put("ok", false)
                outObj.put("output", "Timeout BLE NUS aguardando resposta de '$command'.")
                return outObj.toString()
            }
            outObj.put("ok", AndroidPicoGuard.isWireReplyComplete(rawOutput))
            outObj.put("output", output)
            return outObj.toString()
        }
    }
}
