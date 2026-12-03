package com.panasonic.diga.engineering

import android.os.SystemClock
import org.json.JSONObject
import java.nio.charset.StandardCharsets
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.concurrent.ConcurrentHashMap

private const val ANDROID_NONCE_TTL_MS = 30_000L
private const val MAX_PENDING_NONCES = 64

private val ALLOWED_NATIVE_OP_KINDS = setOf(
    "nor_write", "ram_probe", "serial_interactive", "pico_diag", "android_otg", "android_ble"
)
private val ALLOWED_NONCE_DOMAINS = setOf(
    "android_otg", "android_ble", "nor_write", "serial_interactive", "pico_diag"
)

/**
 * Single-use cryptographic SHA-256 operation nonce store authorizing mutating Android OTG/BLE Pico commands.
 */
internal class AndroidPicoNonceStore {
    private data class NativePendingNonce(
        val opKind: String,
        val target: String,
        val domain: String,
        val expectedDigestHex: String,
        val expiresAtMs: Long
    )

    private val pendingNonces = ConcurrentHashMap<String, NativePendingNonce>()
    private val nonceRng = SecureRandom()

    private fun computeCanonicalNonceDigestHex(domain: String, payload: String): String {
        val canonical = "panadiga-nonce-v1:${domain.trim()}:${payload.trim()}"
        val digest = MessageDigest.getInstance("SHA-256")
            .digest(canonical.toByteArray(StandardCharsets.UTF_8))
        return digest.joinToString("") { "%02x".format(it) }
    }

    fun issueOperationNonceJson(opKind: String, target: String, domain: String, payload: String): String {
        val now = SystemClock.elapsedRealtime()
        pendingNonces.entries.removeIf { it.value.expiresAtMs < now }
        val cleanOpKind = opKind.trim()
        val cleanDomain = domain.trim()
        val cleanTarget = target.trim()
        val res = JSONObject()
        if (cleanOpKind !in ALLOWED_NATIVE_OP_KINDS) {
            res.put("ok", false)
            res.put("output", "Tipo de operação Android inválido: $cleanOpKind")
            return res.toString()
        }
        if (cleanDomain !in ALLOWED_NONCE_DOMAINS) {
            res.put("ok", false)
            res.put("output", "Domínio de nonce Android inválido.")
            return res.toString()
        }
        if (cleanTarget.isBlank()) {
            res.put("ok", false)
            res.put("output", "Target Android inválido (vazio) ao emitir nonce.")
            return res.toString()
        }
        if (pendingNonces.size >= MAX_PENDING_NONCES) {
            res.put("ok", false)
            res.put("output", "Limite de nonces Android pendentes atingido ($MAX_PENDING_NONCES).")
            return res.toString()
        }
        val bytes = ByteArray(16)
        nonceRng.nextBytes(bytes)
        val nonceId = bytes.joinToString("") { "%02x".format(it) }
        val digestHex = computeCanonicalNonceDigestHex(cleanDomain, payload)
        pendingNonces[nonceId] = NativePendingNonce(
            opKind = cleanOpKind,
            target = cleanTarget,
            domain = cleanDomain,
            expectedDigestHex = digestHex,
            expiresAtMs = now + ANDROID_NONCE_TTL_MS
        )
        res.put("ok", true)
        res.put("nonceId", nonceId)
        res.put("digestHex", digestHex)
        return res.toString()
    }

    fun authorizeCommandOrError(command: String, nonceId: String?, channelTag: String): String? {
        val blockedReason = AndroidPicoGuard.validatePicoCommandOrError(command)
        if (blockedReason != null) {
            return blockedReason
        }
        val trimmed = command.trim()
        val words = trimmed.uppercase().split(Regex("\\s+")).filter { it.isNotEmpty() }
        val head = words.firstOrNull() ?: ""
        val (hexOk, decoded) = AndroidPicoGuard.decodeTunnelPayloadResult(head, trimmed)
        if (!hexOk) {
            return "Payload hexadecimal inválido."
        }
        if (!AndroidPicoGuard.commandRequiresNativeNonce(trimmed, decoded)) {
            return null
        }
        val cleanNonce = nonceId?.trim() ?: ""
        if (cleanNonce.isEmpty()) {
            return "Comando mutador '$head' requer nonce nativo de uso único autorizado (Plano B)."
        }
        val pending = pendingNonces.remove(cleanNonce)
            ?: return "Nonce Android inválido, já consumido ou inexistente."
        if (SystemClock.elapsedRealtime() > pending.expiresAtMs) {
            return "Nonce Android expirado."
        }
        if (pending.opKind !in ALLOWED_NATIVE_OP_KINDS || pending.target.isBlank()) {
            return "Metadados opKind/target inválidos no nonce Android."
        }
        val expectedPrefix = when (channelTag) {
            "android_otg" -> "ANDROID-USB-OTG"
            "android_ble" -> "BLE_"
            else -> return "Canal Android desconhecido '$channelTag'."
        }
        val targetUp = pending.target.uppercase()
        if (pending.domain != channelTag || !targetUp.startsWith(expectedPrefix)) {
            return "Nonce Android emitido para canal/destino incompatível (domínio=${pending.domain}, canal=$channelTag)."
        }
        val expectedNow = computeCanonicalNonceDigestHex(pending.domain, trimmed)
        if (!MessageDigest.isEqual(
                pending.expectedDigestHex.toByteArray(StandardCharsets.UTF_8),
                expectedNow.toByteArray(StandardCharsets.UTF_8)
            )
        ) {
            return "Divergência criptográfica no digest SHA-256 do nonce Android."
        }
        return null
    }
}
