package com.panasonic.diga.engineering

import android.util.Log
import android.webkit.WebView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.panasonic.diga.engineering.ir.AndroidIrBridge
import com.panasonic.diga.engineering.ir.executeTransmitWithBackends
import com.panasonic.diga.engineering.ir.isValidSysfsIrPayload
import org.json.JSONObject
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.FixMethodOrder
import org.junit.Test
import org.junit.runner.RunWith
import org.junit.runners.MethodSorters
import java.nio.charset.StandardCharsets

@RunWith(AndroidJUnit4::class)
@FixMethodOrder(MethodSorters.NAME_ASCENDING)
class AndroidSecurityBridgeInstrumentedTest {

    @Test
    fun t1_picoGuardEnforcesLethalMmioIplAndSpanPolicies() {
        val blockedCases = listOf(
            "DUMP 0xC000100C 4",
            "DUMP 0xC000_100C 4",
            "DUMP 0xDC0F0000 4",
            "DUMP 0xC0001000 20",
            "FAST_WRITE 0x84800000 16 CONFIRM_UPPER_NOR",
            "FAST_WRITE 0x80000000 16",
            "FAST_WRITE 0x80000000 16 CONFIRM_UPPER_NOR",
            "FAST_WRITE 0x7FFFFF00 512 CONFIRM_UPPER_NOR",
            "UARTSEND WRITE 0x80000000",
            "UARTSEND W 0x80000000",
            "UARTTXHEX ZZZZ",
            "UARTTXHEX 572030783830303030303030",
        )
        for (cmd in blockedCases) {
            assertNotNull("Expected guard to reject '$cmd'", AndroidPicoGuard.validatePicoCommandOrError(cmd))
        }

        val readOnlyCases = listOf("STATUS", "PINCHECK", "DUMP 0x807F0000 16")
        for (cmd in readOnlyCases) {
            assertNull("Expected '$cmd' to be permitted", AndroidPicoGuard.validatePicoCommandOrError(cmd))
            val (_, decoded) = AndroidPicoGuard.decodeTunnelPayloadResult(cmd.substringBefore(' '), cmd)
            assertFalse("Expected '$cmd' not to require nonce", AndroidPicoGuard.commandRequiresNativeNonce(cmd, decoded))
        }

        val nvramMutate = "FAST_WRITE 0x807F0000 16 CONFIRM_UPPER_NOR"
        assertNull(AndroidPicoGuard.validatePicoCommandOrError(nvramMutate))
        assertTrue(AndroidPicoGuard.commandRequiresNativeNonce(nvramMutate, null))
    }

    @Test
    fun t2_nonceStoreEnforcesChannelAllowlistDigestAndReplayProtection() {
        val store = AndroidPicoNonceStore()

        assertFalse(JSONObject(store.issueOperationNonceJson("nor_write", "", "android_otg", "RESET")).getBoolean("ok"))
        assertFalse(JSONObject(store.issueOperationNonceJson("bad_op", "ANDROID-USB-OTG [1]", "android_otg", "RESET")).getBoolean("ok"))
        assertFalse(JSONObject(store.issueOperationNonceJson("nor_write", "ANDROID-USB-OTG [1]", "bad_domain", "RESET")).getBoolean("ok"))

        val cmd = "FAST_WRITE 0x807F0000 16 CONFIRM_UPPER_NOR"

        val otgBurn = JSONObject(store.issueOperationNonceJson("nor_write", "ANDROID-USB-OTG [SM-T805]", "android_otg", cmd))
        assertTrue(otgBurn.getBoolean("ok"))
        val otgBurnNonce = otgBurn.getString("nonceId")
        assertNotNull(store.authorizeCommandOrError(cmd, otgBurnNonce, "android_ble"))
        assertNotNull(store.authorizeCommandOrError(cmd, otgBurnNonce, "android_otg"))

        val otgValid = JSONObject(store.issueOperationNonceJson("nor_write", "ANDROID-USB-OTG [SM-T805]", "android_otg", cmd))
        assertTrue(otgValid.getBoolean("ok"))
        val otgValidNonce = otgValid.getString("nonceId")
        assertNull(store.authorizeCommandOrError(cmd, otgValidNonce, "android_otg"))
        assertNotNull(store.authorizeCommandOrError(cmd, otgValidNonce, "android_otg"))

        val wrongDomainIssued = JSONObject(store.issueOperationNonceJson("nor_write", "ANDROID-USB-OTG [SM-T805]", "nor_write", cmd))
        assertTrue(wrongDomainIssued.getBoolean("ok"))
        assertNotNull(store.authorizeCommandOrError(cmd, wrongDomainIssued.getString("nonceId"), "android_otg"))

        val wrongPrefixBle = JSONObject(store.issueOperationNonceJson("nor_write", "ANDROID-USB-OTG [SM-T805]", "android_ble", cmd))
        assertTrue(wrongPrefixBle.getBoolean("ok"))
        assertNotNull(store.authorizeCommandOrError(cmd, wrongPrefixBle.getString("nonceId"), "android_ble"))

        val bleBurn = JSONObject(store.issueOperationNonceJson("nor_write", "BLE_PICO_W", "android_ble", cmd))
        assertTrue(bleBurn.getBoolean("ok"))
        val bleBurnNonce = bleBurn.getString("nonceId")
        assertNotNull(store.authorizeCommandOrError("RESET", bleBurnNonce, "android_ble"))
        assertNotNull(store.authorizeCommandOrError(cmd, bleBurnNonce, "android_ble"))

        val bleValid = JSONObject(store.issueOperationNonceJson("nor_write", "BLE_PICO_W", "android_ble", cmd))
        assertTrue(bleValid.getBoolean("ok"))
        val bleValidNonce = bleValid.getString("nonceId")
        assertNull(store.authorizeCommandOrError(cmd, bleValidNonce, "android_ble"))
        assertNotNull(store.authorizeCommandOrError(cmd, bleValidNonce, "android_ble"))
    }

    @Test
    fun t3_irBridgeProbesLiveDeviceAndRejectsInvalidPayloadsSafely() {
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        val irBridge = AndroidIrBridge(ctx)
        assertTrue(irBridge.isAvailable())

        val caps = JSONObject(irBridge.getCapabilitiesJson())
        Log.i("PanadigaIrTest", "CAPS=" + caps.toString())
        assertTrue(caps.has("hasEmitter"))
        val device = caps.getJSONObject("device")
        assertEquals("SM-T805", device.getString("model"))
        assertEquals(29, device.getInt("sdk_int"))

        val saved = JSONObject(irBridge.saveSettings("MICROSECONDS", 9))
        assertEquals("MICROSECONDS", saved.getString("timingUnitOverride"))
        assertEquals(3, saved.getInt("repeatCount"))
        val reloaded = JSONObject(irBridge.getSettingsJson())
        assertEquals("MICROSECONDS", reloaded.getString("timingUnitOverride"))
        assertEquals(3, reloaded.getInt("repeatCount"))
        irBridge.saveSettings("AUTO", 1)

        val badTx = JSONObject(irBridge.transmitPreparedJson(38000, "{not_json", "10,10", 1))
        assertFalse(badTx.getBoolean("ok"))

        val validPatternJson =
            "[3500,1750,436,436,436,1308,436,436,436,436,436,436,436,436,436,436,436,436,436,436,436,436,436,436,436,1308,436,436,436,436,436,436,436,74000]"
        val validSysfs =
            "38000,3500,1750,436,436,436,1308,436,436,436,436,436,436,436,436,436,436,436,436,436,436,436,436,436,436,436,1308,436,436,436,436,436,436,436,74000"
        val liveTx = JSONObject(irBridge.transmitPreparedJson(38000, validPatternJson, validSysfs, 1))
        Log.i("PanadigaIrTest", "LIVE_TX=" + liveTx.toString())
        if (caps.optBoolean("hasEmitter", false)) {
            assertTrue("Expected live IR TX to succeed on SM-T805 emitter: $liveTx", liveTx.getBoolean("ok"))
            assertTrue(liveTx.optString("backendUsed", "").isNotBlank())
        } else {
            assertFalse(liveTx.getBoolean("ok"))
        }
    }

    @Test
    fun t4_emulatedUsbOtgBleAndIrEndToEnd() {
        val store = AndroidPicoNonceStore()
        var nowMs = 100L
        val chunks = listOf("@PICO_RES ok ", "NSW5V=1 VDD=3.29V\r\n", "PICO>")
        var chunkIdx = 0
        var writtenCmd = ""
        val statusRes = JSONObject(
            AndroidPicoUsbTransport.executeTransferWithIo(
                command = "STATUS",
                timeoutMs = 1000,
                maxPacketSize = 64,
                writeBulk = { bytes -> writtenCmd = String(bytes, StandardCharsets.UTF_8); bytes.size },
                readBulk = { buf ->
                    nowMs += 20L
                    if (chunkIdx < chunks.size) {
                        val b = chunks[chunkIdx++].toByteArray(StandardCharsets.UTF_8)
                        System.arraycopy(b, 0, buf, 0, b.size)
                        b.size
                    } else 0
                },
                clockMs = { nowMs }
            )
        )
        assertEquals("STATUS\r\n", writtenCmd)
        assertTrue(statusRes.getBoolean("ok"))
        assertTrue(statusRes.getString("output").contains("NSW5V=1 VDD=3.29V"))

        val mutateCmd = "FAST_WRITE 0x807F0000 16 CONFIRM_UPPER_NOR"
        val otgNonce = JSONObject(
            store.issueOperationNonceJson("nor_write", "ANDROID-USB-OTG [SM-T805]", "android_otg", mutateCmd)
        ).getString("nonceId")
        assertNull(store.authorizeCommandOrError(mutateCmd, otgNonce, "android_otg"))
        var otgMutateDone = false
        val mutateRes = JSONObject(
            AndroidPicoUsbTransport.executeTransferWithIo(
                command = mutateCmd,
                timeoutMs = 1000,
                maxPacketSize = 64,
                writeBulk = { b -> b.size },
                readBulk = { buf ->
                    if (!otgMutateDone) {
                        otgMutateDone = true
                        val b = "@PICO_RES ok\r\nPICO>".toByteArray(StandardCharsets.UTF_8)
                        System.arraycopy(b, 0, buf, 0, b.size)
                        b.size
                    } else 0
                },
                clockMs = { nowMs }
            )
        )
        assertTrue(mutateRes.getBoolean("ok"))
        assertNotNull(store.authorizeCommandOrError(mutateCmd, otgNonce, "android_otg"))

        var partialClock = 0L
        var partialSent = false
        val truncatedUsb = JSONObject(
            AndroidPicoUsbTransport.executeTransferWithIo(
                command = "STATUS",
                timeoutMs = 400,
                maxPacketSize = 64,
                writeBulk = { b -> b.size },
                readBulk = { buf ->
                    partialClock += 250L
                    if (!partialSent) {
                        partialSent = true
                        val b = "PARTIAL_NO_EOL".toByteArray(StandardCharsets.UTF_8)
                        System.arraycopy(b, 0, buf, 0, b.size)
                        b.size
                    } else 0
                },
                clockMs = { partialClock }
            )
        )
        assertFalse(truncatedUsb.getBoolean("ok"))
        assertEquals("PARTIAL_NO_EOL", truncatedUsb.getString("output"))

        var floodStep = 0
        val bigBlock = ByteArray(128 * 1024) { 'B'.code.toByte() }
        val floodRes = JSONObject(
            AndroidPicoUsbTransport.executeTransferWithIo(
                command = "DUMP 0x807F0000 16",
                timeoutMs = 2000,
                maxPacketSize = 128 * 1024,
                writeBulk = { b -> b.size },
                readBulk = { buf ->
                    when {
                        floodStep < 20 -> {
                            floodStep++
                            System.arraycopy(bigBlock, 0, buf, 0, bigBlock.size)
                            bigBlock.size
                        }
                        floodStep == 20 -> {
                            floodStep++
                            val tail = "\r\nPICO>".toByteArray(StandardCharsets.UTF_8)
                            System.arraycopy(tail, 0, buf, 0, tail.size)
                            tail.size
                        }
                        else -> 0
                    }
                },
                clockMs = { 0L }
            )
        )
        assertTrue(floodRes.getBoolean("ok"))
        assertTrue(floodRes.getString("output").length <= AndroidPicoGuard.MAX_WIRE_RX_BUFFER_CHARS)
        assertTrue(floodRes.getString("output").endsWith("PICO>"))

        val bleTxChunks = mutableListOf<ByteArray>()
        val bleRxBuf = StringBuilder()
        var blePolls = 0
        var bleClock = 0L
        val bleOk = JSONObject(
            AndroidPicoBleTransport.executeChunkedTransferWithIo(
                command = mutateCmd,
                timeoutMs = 1000,
                writeChunkAck = { chunk -> bleTxChunks.add(chunk); Pair(true, 0) },
                resetRx = { bleRxBuf.setLength(0) },
                snapshotRx = { bleRxBuf.toString() },
                clockMs = { bleClock },
                sleepMs = {
                    bleClock += 100L
                    if (blePolls == 0) AndroidPicoGuard.appendBoundedRx(bleRxBuf, "@PICO_RES ok\r\n")
                    else AndroidPicoGuard.appendBoundedRx(bleRxBuf, "PICO>")
                    blePolls++
                }
            )
        )
        assertEquals(listOf(20, 20, 4), bleTxChunks.map { it.size })
        assertArrayEquals((mutateCmd + "\r\n").toByteArray(StandardCharsets.UTF_8), bleTxChunks.reduce { a, b -> a + b })
        assertTrue(bleOk.getBoolean("ok"))

        var ackCount = 0
        val bleAckFail = JSONObject(
            AndroidPicoBleTransport.executeChunkedTransferWithIo(
                command = mutateCmd,
                timeoutMs = 1000,
                writeChunkAck = { ackCount++; if (ackCount == 2) Pair(true, 133) else Pair(true, 0) },
                resetRx = {},
                snapshotRx = { "" },
                clockMs = { 0L },
                sleepMs = {}
            )
        )
        assertFalse(bleAckFail.getBoolean("ok"))
        assertEquals(2, ackCount)

        var bleTruncClock = 0L
        val bleTruncRx = StringBuilder("PARTIAL_BLE")
        val bleTrunc = JSONObject(
            AndroidPicoBleTransport.executeChunkedTransferWithIo(
                command = "STATUS",
                timeoutMs = 500,
                writeChunkAck = { Pair(true, 0) },
                resetRx = {},
                snapshotRx = { bleTruncRx.toString() },
                clockMs = { bleTruncClock },
                sleepMs = { bleTruncClock += 300L }
            )
        )
        assertFalse(bleTrunc.getBoolean("ok"))

        assertFalse(isValidSysfsIrPayload("38000; rm -rf /"))
        val irRes = executeTransmitWithBackends(
            carrierHz = 38000,
            encodedPattern = intArrayOf(10, 10),
            sysfsPayload = "38000,10,10",
            repeatCount = 2,
            hasEmitter = true,
            trySysfsDirect = { true },
            shouldUnlockSu = { false },
            unlockSu = {},
            canTrySysfsSu = { false },
            trySysfsSu = { false },
            tryLegacyIrda = { false },
            tryConsumerIr = { _, _ -> }
        )
        assertEquals("sysfs_direct", irRes.getOrThrow())
    }

    @Test
    fun t5_picoBridgeExecutesUnderMainActivityAndFailsClosedWhenBleDisconnected() {
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val bridge = AndroidPicoBridge(activity, WebView(activity))
                assertTrue(bridge.isAvailable())

                val caps = JSONObject(bridge.getCapabilitiesJson())
                assertEquals("android", caps.getString("platform"))
                assertTrue(caps.has("usbHostSupported"))
                assertTrue(caps.has("bleSupported"))
                assertTrue(caps.has("bluetoothEnabled"))

                val issued = JSONObject(
                    bridge.issueOperationNonce(
                        "nor_write",
                        "ANDROID-USB-OTG [SM-T805]",
                        "android_otg",
                        "FAST_WRITE 0x807F0000 16 CONFIRM_UPPER_NOR"
                    )
                )
                assertTrue(issued.getBoolean("ok"))
                assertTrue(issued.optString("nonceId", "").isNotBlank())

                val bleDisconnectedStatus = JSONObject(bridge.sendBleCommand("STATUS", 1000))
                assertFalse(bleDisconnectedStatus.getBoolean("ok"))

                val unauthedMutate = JSONObject(bridge.sendBleCommand("FAST_WRITE 0x807F0000 16 CONFIRM_UPPER_NOR", 1000))
                assertFalse(unauthedMutate.getBoolean("ok"))
                assertTrue(unauthedMutate.getString("output").contains("BLOCKED (E05)"))

                bridge.disconnectBleNus()
                bridge.disconnectBleNus()
            }
        }
    }

    @Test
    fun t6_secondMainActivityLaunchIsolatedByOrchestrator() {
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val ir = AndroidIrBridge(activity)
                val pico = AndroidPicoBridge(activity, WebView(activity))
                assertTrue(ir.isAvailable())
                assertTrue(pico.isAvailable())
                assertTrue(JSONObject(ir.getCapabilitiesJson()).has("hasEmitter"))
                assertEquals("android", JSONObject(pico.getCapabilitiesJson()).getString("platform"))
            }
        }
    }
}
