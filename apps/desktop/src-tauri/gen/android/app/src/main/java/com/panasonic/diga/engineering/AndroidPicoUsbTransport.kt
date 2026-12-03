package com.panasonic.diga.engineering

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.hardware.usb.UsbConstants
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbDeviceConnection
import android.hardware.usb.UsbEndpoint
import android.hardware.usb.UsbInterface
import android.hardware.usb.UsbManager
import android.os.Build
import android.os.SystemClock
import org.json.JSONArray
import org.json.JSONObject
import java.nio.charset.StandardCharsets
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

private const val USB_PERMISSION_ACTION = "com.panasonic.diga.engineering.USB_PERMISSION"
private const val RASPBERRY_PI_VID = 0x2E8A
private const val PICO_BOOTSEL_PID = 0x0003

/**
 * Android USB Host OTG CDC-ACM transport for Raspberry Pi Pico (VID 0x2E8A).
 */
internal class AndroidPicoUsbTransport(
    private val activity: TauriActivity,
    private val ioLock: Any
) {
    private val usbManager: UsbManager? =
        activity.getSystemService(Context.USB_SERVICE) as? UsbManager

    private var usbConn: UsbDeviceConnection? = null
    private var usbControlIface: UsbInterface? = null
    private var usbDataIface: UsbInterface? = null
    private var usbInEp: UsbEndpoint? = null
    private var usbOutEp: UsbEndpoint? = null
    private var activeUsbDeviceName: String = ""

    fun listDevicesJson(): String {
        val arr = JSONArray()
        val mgr = usbManager ?: return arr.toString()
        for (dev in mgr.deviceList.values) {
            val isRpi = dev.vendorId == RASPBERRY_PI_VID
            val isBootsel = isRpi && dev.productId == PICO_BOOTSEL_PID
            val item = JSONObject()
            item.put("deviceName", dev.deviceName)
            item.put("vendorId", dev.vendorId)
            item.put("productId", dev.productId)
            item.put("productName", dev.productName ?: "USB Serial Device")
            item.put("isRaspberryPi", isRpi)
            item.put("isBootsel", isBootsel)
            arr.put(item)
        }
        return arr.toString()
    }

    fun connect(targetDeviceName: String): String {
        val res = JSONObject()
        val mgr = usbManager
        if (mgr == null) {
            res.put("connected", false)
            res.put("message", "Android UsbManager indisponível neste dispositivo.")
            return res.toString()
        }

        val dev = mgr.deviceList.values.firstOrNull {
            if (targetDeviceName.isNotBlank() && !targetDeviceName.startsWith("ANDROID-USB-OTG")) {
                it.deviceName == targetDeviceName
            } else {
                it.vendorId == RASPBERRY_PI_VID && it.productId != PICO_BOOTSEL_PID
            }
        }

        if (dev == null) {
            res.put("connected", false)
            res.put("message", "Nenhum dispositivo Raspberry Pi Pico conectado via cabo USB-C OTG.")
            return res.toString()
        }

        if (!ensureUsbPermission(mgr, dev)) {
            res.put("connected", false)
            res.put("message", "Permissão USB OTG recusada pelo usuário.")
            return res.toString()
        }

        synchronized(ioLock) {
            closeLocked()
            val conn = mgr.openDevice(dev)
            if (conn == null) {
                res.put("connected", false)
                res.put("message", "Falha ao abrir interface USB OTG para ${dev.deviceName}.")
                return res.toString()
            }

            var ctrlIf: UsbInterface? = null
            var dataIf: UsbInterface? = null
            var inEp: UsbEndpoint? = null
            var outEp: UsbEndpoint? = null

            for (i in 0 until dev.interfaceCount) {
                val intf = dev.getInterface(i)
                if (intf.interfaceClass == UsbConstants.USB_CLASS_COMM && ctrlIf == null) {
                    ctrlIf = intf
                }
                for (e in 0 until intf.endpointCount) {
                    val ep = intf.getEndpoint(e)
                    if (ep.type == UsbConstants.USB_ENDPOINT_XFER_BULK) {
                        if (ep.direction == UsbConstants.USB_DIR_IN && inEp == null) inEp = ep
                        if (ep.direction == UsbConstants.USB_DIR_OUT && outEp == null) outEp = ep
                        if (dataIf == null) dataIf = intf
                    }
                }
            }

            if (dataIf == null || inEp == null || outEp == null) {
                conn.close()
                res.put("connected", false)
                res.put("message", "Interface CDC ACM Bulk IN/OUT não encontrada em ${dev.productName ?: dev.deviceName}.")
                return res.toString()
            }

            if (ctrlIf != null) conn.claimInterface(ctrlIf, true)
            if (!conn.claimInterface(dataIf, true)) {
                conn.close()
                res.put("connected", false)
                res.put("message", "Falha ao reivindicar interface CDC Data USB OTG.")
                return res.toString()
            }

            configureCdcAcmLine(conn)
            usbConn = conn
            usbControlIface = ctrlIf
            usbDataIface = dataIf
            usbInEp = inEp
            usbOutEp = outEp
            activeUsbDeviceName = dev.deviceName
        }

        res.put("connected", true)
        res.put("deviceName", activeUsbDeviceName)
        res.put("message", "USB OTG CDC conectado: ${dev.productName ?: dev.deviceName} (115200 bps)")
        return res.toString()
    }

    fun disconnect() {
        synchronized(ioLock) { closeLocked() }
    }

    fun executeTransfer(command: String, timeoutMs: Int): String {
        val outObj = JSONObject()
        synchronized(ioLock) {
            val conn = usbConn
            val outEp = usbOutEp
            val inEp = usbInEp
            if (conn == null || outEp == null || inEp == null) {
                outObj.put("ok", false)
                outObj.put("output", "USB OTG desconectado.")
                return outObj.toString()
            }
            return executeTransferWithIo(
                command = command,
                timeoutMs = timeoutMs,
                maxPacketSize = inEp.maxPacketSize,
                writeBulk = { payload -> conn.bulkTransfer(outEp, payload, payload.size, 1500) },
                readBulk = { buf -> conn.bulkTransfer(inEp, buf, buf.size, 250) },
                clockMs = SystemClock::elapsedRealtime
            )
        }
    }

    companion object {
        internal fun executeTransferWithIo(
            command: String,
            timeoutMs: Int,
            maxPacketSize: Int,
            writeBulk: (ByteArray) -> Int,
            readBulk: (ByteArray) -> Int,
            clockMs: () -> Long = SystemClock::elapsedRealtime
        ): String {
            val outObj = JSONObject()
            val payload = (command.trim() + "\r\n").toByteArray(StandardCharsets.UTF_8)
            val sent = writeBulk(payload)
            if (sent < 0) {
                outObj.put("ok", false)
                outObj.put("output", "Falha ao transmitir comando pela porta USB OTG.")
                return outObj.toString()
            }

            val buf = ByteArray(maxOf(64, maxPacketSize))
            val sb = StringBuilder()
            val deadline = clockMs() + timeoutMs.coerceIn(400, 125000)
            while (clockMs() < deadline) {
                val n = readBulk(buf)
                if (n > 0) {
                    val chunkText = String(buf, 0, minOf(n, buf.size), StandardCharsets.UTF_8)
                    AndroidPicoGuard.appendBoundedRx(sb, chunkText)
                    if (AndroidPicoGuard.isWireReplyComplete(sb.toString())) {
                        break
                    }
                }
            }
            val rawOutput = sb.toString()
            val output = rawOutput.trim()
            if (output.isEmpty()) {
                outObj.put("ok", false)
                outObj.put("output", "Timeout USB OTG aguardando resposta de '$command'.")
                return outObj.toString()
            }
            outObj.put("ok", AndroidPicoGuard.isWireReplyComplete(rawOutput))
            outObj.put("output", output)
            return outObj.toString()
        }
    }

    private fun ensureUsbPermission(mgr: UsbManager, dev: UsbDevice): Boolean {
        if (mgr.hasPermission(dev)) return true
        val latch = CountDownLatch(1)
        var granted = false
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(context: Context?, intent: Intent?) {
                if (intent?.action == USB_PERMISSION_ACTION) {
                    granted = intent.getBooleanExtra(UsbManager.EXTRA_PERMISSION_GRANTED, false)
                    latch.countDown()
                }
            }
        }
        val filter = IntentFilter(USB_PERMISSION_ACTION)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            activity.registerReceiver(receiver, filter, Context.RECEIVER_NOT_EXPORTED)
        } else {
            @Suppress("DEPRECATION")
            activity.registerReceiver(receiver, filter)
        }
        val flags = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0
        val permissionIntent = Intent(USB_PERMISSION_ACTION).setPackage(activity.packageName)
        val pi = PendingIntent.getBroadcast(activity, 0, permissionIntent, flags)
        mgr.requestPermission(dev, pi)
        latch.await(20, TimeUnit.SECONDS)
        runCatching { activity.unregisterReceiver(receiver) }
        return granted
    }

    private fun configureCdcAcmLine(conn: UsbDeviceConnection) {
        // 115200 bps, 1 stop bit (0), no parity (0), 8 data bits (8)
        val lineCoding = byteArrayOf(0x00, 0xC2.toByte(), 0x01, 0x00, 0x00, 0x00, 0x08)
        conn.controlTransfer(0x21, 0x20, 0, 0, lineCoding, lineCoding.size, 500)
        // Assert DTR (bit 0) + RTS (bit 1) so TinyUSB stdio recognizes terminal active
        conn.controlTransfer(0x21, 0x22, 0x0003, 0, null, 0, 500)
    }

    private fun closeLocked() {
        usbDataIface?.let { usbConn?.releaseInterface(it) }
        usbControlIface?.let { usbConn?.releaseInterface(it) }
        usbConn?.close()
        usbConn = null
        usbControlIface = null
        usbDataIface = null
        usbInEp = null
        usbOutEp = null
        activeUsbDeviceName = ""
    }
}
