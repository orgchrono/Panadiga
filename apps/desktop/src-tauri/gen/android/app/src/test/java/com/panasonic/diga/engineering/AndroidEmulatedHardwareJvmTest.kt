package com.panasonic.diga.engineering

import com.panasonic.diga.engineering.ir.executeTransmitWithBackends
import com.panasonic.diga.engineering.ir.isValidSysfsIrPayload
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.charset.StandardCharsets

class AndroidEmulatedHardwareJvmTest {

    @Test
    fun chunkBlePayloadSplitsPayloadsIntoDeterministic20ByteFrames() {
        assertTrue(AndroidPicoGuard.chunkBlePayload(ByteArray(0)).isEmpty())

        val ping = "PING\n".toByteArray(StandardCharsets.UTF_8)
        val single = AndroidPicoGuard.chunkBlePayload(ping)
        assertEquals(listOf(5), single.map { it.size })

        val exact = ByteArray(20) { idx -> (idx + 1).toByte() }
        assertEquals(listOf(20), AndroidPicoGuard.chunkBlePayload(exact).map { it.size })

        val cmd = "FAST_WRITE 0x807F0000 16 CONFIRM_UPPER_NOR\r\n".toByteArray(StandardCharsets.UTF_8)
        assertEquals(44, cmd.size)
        val chunks = AndroidPicoGuard.chunkBlePayload(cmd)
        assertEquals(listOf(20, 20, 4), chunks.map { it.size })
        val reassembled = ByteArray(chunks.sumOf { it.size })
        var pos = 0
        for (c in chunks) {
            System.arraycopy(c, 0, reassembled, pos, c.size)
            pos += c.size
        }
        assertArrayEquals(cmd, reassembled)

        val rejectedZero = runCatching { AndroidPicoGuard.chunkBlePayload(ping, 0) }
        assertTrue(rejectedZero.isFailure)
    }

    @Test
    fun appendBoundedRxCapsAtTwoMiBAndPreservesTailTerminator() {
        val small = StringBuilder()
        AndroidPicoGuard.appendBoundedRx(small, "PING\r\n", 32)
        assertEquals("PING\r\n", small.toString())

        val bounded = StringBuilder()
        AndroidPicoGuard.appendBoundedRx(bounded, "0123456789", 16)
        AndroidPicoGuard.appendBoundedRx(bounded, "ABCDEF\r\nPICO>", 16)
        assertEquals(16, bounded.length)
        assertTrue(bounded.toString().endsWith("\r\nPICO>"))

        val flood = StringBuilder()
        val quarterMeg = "A".repeat(256 * 1024)
        repeat(12) {
            AndroidPicoGuard.appendBoundedRx(flood, quarterMeg)
        }
        AndroidPicoGuard.appendBoundedRx(flood, "\r\nPICO>")
        assertEquals(AndroidPicoGuard.MAX_WIRE_RX_BUFFER_CHARS, flood.length)
        assertTrue(flood.toString().endsWith("\r\nPICO>"))
        assertTrue(AndroidPicoGuard.isWireReplyComplete(flood.toString()))
    }

    @Test
    fun wireReplyCompletenessAndPolicyCoverFramedAndPartialResponses() {
        assertFalse(AndroidPicoGuard.isWireReplyComplete(""))
        assertFalse(AndroidPicoGuard.isWireReplyComplete("   \t "))
        assertFalse(AndroidPicoGuard.isWireReplyComplete("@PICO_RES ok"))
        assertFalse(AndroidPicoGuard.isWireReplyComplete("@PICO_EVT boot=1\n"))
        assertTrue(AndroidPicoGuard.isWireReplyComplete("@PICO_RES ok\r\n"))
        assertTrue(AndroidPicoGuard.isWireReplyComplete("data\nPANADIGA>"))

        assertNotNull(AndroidPicoGuard.validatePicoCommandOrError("FAST_WRITE 0x80000000 16 CONFIRM_UPPER_NOR"))
        assertNotNull(AndroidPicoGuard.validatePicoCommandOrError("DUMP 0xC000100C 4"))
        assertNull(AndroidPicoGuard.validatePicoCommandOrError("STATUS"))
    }

    @Test
    fun irDispatchRejectsInjectionFollowsFallbackOrderAndClampsRepeats() {
        assertTrue(isValidSysfsIrPayload("38000,128,128,64"))
        assertFalse(isValidSysfsIrPayload(""))
        assertFalse(isValidSysfsIrPayload("38000; rm -rf /"))
        assertFalse(isValidSysfsIrPayload((1..2050).joinToString(",") { "10" }))

        val noEmitter = executeTransmitWithBackends(
            carrierHz = 38000,
            encodedPattern = intArrayOf(10, 10),
            sysfsPayload = "38000,10,10",
            repeatCount = 1,
            hasEmitter = false,
            trySysfsDirect = { false },
            shouldUnlockSu = { false },
            unlockSu = {},
            canTrySysfsSu = { false },
            trySysfsSu = { false },
            tryLegacyIrda = { false },
            tryConsumerIr = { _, _ -> },
        )
        assertTrue(noEmitter.isFailure)

        var sysfsTouched = false
        var consumerCalls = 0
        val injected = executeTransmitWithBackends(
            carrierHz = 38000,
            encodedPattern = intArrayOf(10, 10),
            sysfsPayload = "38000; id",
            repeatCount = 9,
            hasEmitter = true,
            trySysfsDirect = { sysfsTouched = true; true },
            shouldUnlockSu = { sysfsTouched = true; true },
            unlockSu = { sysfsTouched = true },
            canTrySysfsSu = { sysfsTouched = true; true },
            trySysfsSu = { sysfsTouched = true; true },
            tryLegacyIrda = { sysfsTouched = true; true },
            tryConsumerIr = { _, _ -> consumerCalls++ },
        )
        assertEquals("consumer_ir_manager", injected.getOrThrow())
        assertFalse(sysfsTouched)
        assertEquals(3, consumerCalls)

        var unlocked = false
        val unlockedBackend = executeTransmitWithBackends(
            carrierHz = 38000,
            encodedPattern = intArrayOf(10, 10),
            sysfsPayload = "38000,10,10",
            repeatCount = 1,
            hasEmitter = true,
            trySysfsDirect = { unlocked },
            shouldUnlockSu = { !unlocked },
            unlockSu = { unlocked = true },
            canTrySysfsSu = { false },
            trySysfsSu = { false },
            tryLegacyIrda = { false },
            tryConsumerIr = { _, _ -> },
        )
        assertEquals("sysfs_su_unlock", unlockedBackend.getOrThrow())

        val suBackend = executeTransmitWithBackends(
            carrierHz = 38000,
            encodedPattern = intArrayOf(10, 10),
            sysfsPayload = "38000,10,10",
            repeatCount = 1,
            hasEmitter = true,
            trySysfsDirect = { false },
            shouldUnlockSu = { false },
            unlockSu = {},
            canTrySysfsSu = { true },
            trySysfsSu = { true },
            tryLegacyIrda = { false },
            tryConsumerIr = { _, _ -> },
        )
        assertEquals("sysfs_su", suBackend.getOrThrow())

        val legacyBackend = executeTransmitWithBackends(
            carrierHz = 38000,
            encodedPattern = intArrayOf(10, 10),
            sysfsPayload = "38000,10,10",
            repeatCount = 1,
            hasEmitter = true,
            trySysfsDirect = { false },
            shouldUnlockSu = { false },
            unlockSu = {},
            canTrySysfsSu = { false },
            trySysfsSu = { false },
            tryLegacyIrda = { true },
            tryConsumerIr = { _, _ -> },
        )
        assertEquals("legacy_irda", legacyBackend.getOrThrow())
    }
}
