package com.panasonic.diga.engineering

private const val PICO_CLI_LINE_MAX_CHARS = 512
private const val CS0_CACHED_BASE = 0x80000000L
private const val CS0_UNCACHED_BASE = 0x84000000L
private const val CS0_APERTURE_END = 0x88000000L
private const val CS0_PRIMARY_SPAN_8MB = 0x00800000L
private const val IPL_LAYER1_SPAN_256K = 0x00040000L

private val ALLOWED_PICO_COMMAND_HEADS = setOf(
    "PINCHECK", "BUSDIAG", "SNIFF", "ISOLATE", "ENGAGE", "RESET", "IDENTIFY", "BREAK_IN", "JOB",
    "AUTODETECT", "CFI", "FLASH_SIZE", "DUMP", "BOOTCAP", "UARTMON", "JIGBOOT", "JIGPIN", "BAUD",
    "FRAMING", "BAUDSCAN", "UARTSTREAM", "HEXCAP", "UARTTXHEX", "WAITTX", "PWRTRACE", "BOOTTRACE",
    "BOOTFOLLOW", "PIOLOGIC", "SDSNIFF", "JIGSWEEP", "PANARSP", "DIAGWATCH", "IRTX", "DRVPANA",
    "BRIDGE", "FMUSCAN", "FMUTEST", "FMUBATCH", "UARTSEND", "UARTPROBE", "PING", "STATUS",
    "BANNER", "WDT", "LED", "BOOTSEL", "SELFTEST", "TARGET_PROFILE", "VAULT", "BLACKBOX",
    "PROBE_CFG", "RECIPE", "BGO_INSPECT", "EEMUL_INSPECT", "IRRX", "SERVMACRO", "MMIO_SNAP",
    "PWROSC", "TBUSSNIFF", "M0KEEPALIVE", "I2C_SCAN", "EEPROM", "USBMODE", "BLE", "BLE_NOR_AUTH",
    "NOR_MAP", "FAST_READ", "FAST_WRITE", "HOTPLUG", "LIVE_MAP", "STREAM", "TRAP", "PAYLOAD",
    "SECTOR", "CRYPTO", "DECOMP", "GPS", "ROUTE", "XRAY", "SURG",
    "VDD", "HELP", "?", "BOOT_PROFILE", "GDB", "HIZ", "PROBE", "AUTOPROBE", "IR", "FAST_ERASE",
    "FAULTACK"
)

private val LEGACY_CLI_STATUS_REGEX = Regex(
    "^[A-Z0-9_]+:\\s+(?:OK|ERROR|ERR|FAILED|OFFLINE|TIMEOUT|DONE)\\b"
)

/**
 * Pure Fail-Closed CLI Command Policy, AM34 Address Guard, Tunnel Hex Decoder,
 * and Wire Reply Terminator matching desktop/Rust telemetry rules.
 */
internal object AndroidPicoGuard {
    internal const val MAX_WIRE_RX_BUFFER_CHARS = 2 * 1024 * 1024

    internal fun appendBoundedRx(
        buffer: StringBuilder,
        text: String,
        maxChars: Int = MAX_WIRE_RX_BUFFER_CHARS
    ) {
        if (maxChars <= 0 || text.isEmpty()) return
        if (text.length >= maxChars) {
            buffer.setLength(0)
            buffer.append(text, text.length - maxChars, text.length)
            return
        }
        val overflow = (buffer.length + text.length) - maxChars
        if (overflow > 0) {
            buffer.delete(0, overflow)
        }
        buffer.append(text)
    }

    internal fun chunkBlePayload(payload: ByteArray, chunkSize: Int = 20): List<ByteArray> {
        require(chunkSize > 0) { "BLE GATT chunkSize must be positive" }
        if (payload.isEmpty()) return emptyList()
        val chunks = ArrayList<ByteArray>((payload.size + chunkSize - 1) / chunkSize)
        var offset = 0
        while (offset < payload.size) {
            val end = minOf(offset + chunkSize, payload.size)
            chunks.add(payload.copyOfRange(offset, end))
            offset = end
        }
        return chunks
    }

    private fun parseHexAddrOrNull(tok: String): Long? {
        val noUs = tok.trim().replace("_", "")
        val hasPrefix = noUs.startsWith("0X")
        val hex = if (hasPrefix) noUs.removePrefix("0X") else noUs
        if (hex.isEmpty() || hex.length > 8 || !hex.all { it in '0'..'9' || it in 'A'..'F' }) {
            return null
        }
        if (!hasPrefix && hex.length < 8) {
            return null
        }
        return hex.toLongOrNull(16)
    }

    private fun parseSpanOrDefault(tok: String?): Long {
        if (tok.isNullOrBlank()) return 4L
        val clean = tok.trim().replace("_", "").removePrefix("0X")
        if (clean.isEmpty()) return 4L
        if (clean.length > 8) {
            return if (clean.all { it in '0'..'9' || it in 'A'..'F' }) 0x10000000L else 4L
        }
        val dec = clean.toLongOrNull(10) ?: 0L
        val hex = clean.toLongOrNull(16) ?: 0L
        val best = maxOf(dec, hex).coerceAtMost(0x10000000L)
        return if (best > 0L) best else 4L
    }

    private fun touchesLethalMmioText(upperText: String): Boolean {
        val compact = upperText.replace("_", "")
        if (compact.contains("C000100C") || compact.contains("DC0F0000")) {
            return true
        }
        val toks = upperText.split(Regex("[^0-9A-Z_]+")).filter { it.isNotEmpty() }
        return toks.withIndex().any { (idx, tok) ->
            val addr = parseHexAddrOrNull(tok) ?: return@any false
            val span = maxOf(4L, parseSpanOrDefault(toks.getOrNull(idx + 1)))
            val end = addr + span
            if (end > 0x100000000L) return@any true
            val hit0 = addr < 0xC0001010L && end > 0xC000100CL
            val hit1 = addr < 0xDC0F0010L && end > 0xDC0F0000L
            hit0 || hit1
        }
    }

    private fun decodeStrictHexAscii(hexTok: String): String? {
        val cleanHex = hexTok.trim()
        if (cleanHex.isEmpty() || cleanHex.length % 2 != 0 ||
            !cleanHex.all { it in '0'..'9' || it in 'A'..'F' || it in 'a'..'f' }
        ) {
            return null
        }
        return cleanHex.chunked(2).joinToString("") {
            val code = it.toInt(16)
            if (code in 0x20..0x7E) code.toChar().toString() else " "
        }
    }

    private fun extractWaitTxPayloadToken(trimmedCmd: String): String? {
        val quoteParts = trimmedCmd.split('"')
        if (quoteParts.size >= 3) {
            return quoteParts[2].trim().split(Regex("\\s+")).firstOrNull()?.takeIf { it.isNotEmpty() }
        }
        return trimmedCmd.split(Regex("\\s+")).getOrNull(4)
    }

    fun decodeTunnelPayloadResult(head: String, trimmedCmd: String): Pair<Boolean, String?> {
        val rawBody = trimmedCmd.substring(head.length).trimStart()
        val inner = if (rawBody.uppercase().startsWith("LOW:")) {
            rawBody.substring(4).trimStart()
        } else {
            rawBody
        }
        return when (head) {
            "UARTSEND", "DIAGWATCH" -> Pair(true, inner)
            "PANARSP" -> {
                val chunks = mutableListOf<String>()
                for (tok in inner.split(Regex("\\s+"))) {
                    if (tok.length >= 4 && tok.substring(0, 4).equals("HEX:", ignoreCase = true)) {
                        val decoded = decodeStrictHexAscii(tok.substring(4)) ?: return Pair(false, null)
                        chunks.add(decoded)
                    }
                }
                val combined = if (chunks.isEmpty()) inner else "$inner ${chunks.joinToString(" ")}"
                Pair(true, combined)
            }
            "UARTTXHEX" -> {
                val tok = inner.split(Regex("\\s+")).firstOrNull()?.takeIf { it.isNotEmpty() }
                    ?: return Pair(true, null)
                if (tok.equals("BRK", ignoreCase = true) || tok.equals("BREAK", ignoreCase = true)) {
                    return Pair(true, null)
                }
                val decoded = decodeStrictHexAscii(tok) ?: return Pair(false, null)
                Pair(true, decoded)
            }
            "WAITTX" -> {
                val tok = extractWaitTxPayloadToken(trimmedCmd) ?: return Pair(true, null)
                if (tok.equals("BRK", ignoreCase = true) || tok.equals("BREAK", ignoreCase = true)) {
                    return Pair(true, null)
                }
                val decoded = decodeStrictHexAscii(tok) ?: return Pair(false, null)
                Pair(true, decoded)
            }
            else -> Pair(true, null)
        }
    }

    private fun parseTokenAddrForPolicy(tok: String): Long? {
        val noUs = tok.trim().trimEnd(',', ';').replace("_", "").uppercase()
        val rspOpMatch = Regex("^\\$?[MX](0X[0-9A-F]{1,8}|[0-9A-F]{8})$").find(noUs)
        val afterOp = rspOpMatch?.groupValues?.get(1) ?: noUs
        return parseHexAddrOrNull(afterOp.removePrefix("$"))
    }

    private fun touchesCs0AliasOrStraddle(addr: Long, span: Long): Boolean {
        val end = addr + span
        if (end > 0x100000000L) return true
        val touchesCs0 = addr < CS0_APERTURE_END && end > CS0_CACHED_BASE
        if (!touchesCs0) return false
        val inCached8M = addr >= CS0_CACHED_BASE && end <= (CS0_CACHED_BASE + CS0_PRIMARY_SPAN_8MB)
        val inUncached8M = addr >= CS0_UNCACHED_BASE && end <= (CS0_UNCACHED_BASE + CS0_PRIMARY_SPAN_8MB)
        return !(inCached8M || inUncached8M)
    }

    private fun touchesCriticalIplSpan(addr: Long, span: Long): Boolean {
        val end = addr + span
        if (end > 0x100000000L) return true
        val hitCached = addr < (CS0_CACHED_BASE + IPL_LAYER1_SPAN_256K) && end > CS0_CACHED_BASE
        val hitUncached = addr < (CS0_UNCACHED_BASE + IPL_LAYER1_SPAN_256K) && end > CS0_UNCACHED_BASE
        return hitCached || hitUncached
    }

    private fun isCaseSensitiveRspWriteWord(rawW: String): Boolean {
        if (rawW.startsWith("\$M") || rawW.startsWith("\$X")) return true
        if (rawW.startsWith("M") || rawW.startsWith("X")) {
            val rest = rawW.substring(1).replace(Regex("^0[xX]"), "").replace("_", "")
            return rest.length >= 8 && rest.all { it in '0'..'9' || it in 'A'..'F' || it in 'a'..'f' }
        }
        return false
    }

    fun textHasWriteIntent(rawText: String): Boolean {
        val trimmed = rawText.trim()
        if (trimmed.startsWith("$")) {
            val body = trimmed.substring(1)
            val bodyUp = body.uppercase()
            if (body.startsWith("M") || body.startsWith("X") ||
                bodyUp.startsWith("VFLASHERASE") || bodyUp.startsWith("VFLASHWRITE") ||
                bodyUp.startsWith("QRCMD")
            ) {
                return true
            }
        }
        val writeVerbs = setOf(
            "WRITE", "WRITE32", "ERASE", "PATCH", "FORMAT", "JUMP", "PANAMON_TXN",
            "NORUNLOCK", "QRCMD", "FAST_WRITE", "FAST_ERASE",
            "WRITEMEM", "MEMW", "MW", "MB", "MH", "WB", "WH", "WW",
            "PW", "PB", "PH", "PO", "EB", "EW", "SW", "POKE", "WMEM",
            "JEDEC", "JEDEC_ERASE", "JEDEC_PROG", "BGO_BITCLEAR",
            "CALL", "PASSTHROUGH", "VFLASH", "PROG", "MEMSET", "BURN"
        )
        val words = trimmed.split(Regex("[^0-9A-Za-z_$]+")).filter { it.isNotEmpty() }
        return words.withIndex().any { (idx, rawW) ->
            val wUp = rawW.uppercase()
            val wBare = wUp.removePrefix("$")
            wBare in writeVerbs ||
                ((wBare == "W" || wBare == "E" || wBare == "P") && idx + 1 < words.size) ||
                isCaseSensitiveRspWriteWord(rawW)
        }
    }

    fun validatePicoCommandOrError(command: String): String? {
        val trimmed = command.trim()
        if (trimmed.isEmpty()) {
            return "Comando Pico vazio."
        }
        if (trimmed.length > PICO_CLI_LINE_MAX_CHARS || trimmed.any { it.code < 0x20 || it.code > 0x7E }) {
            return "Comando deve ter <= $PICO_CLI_LINE_MAX_CHARS chars ASCII imprimíveis em linha única."
        }
        val upper = trimmed.uppercase()
        val words = upper.split(Regex("\\s+")).filter { it.isNotEmpty() }
        val head = words.firstOrNull() ?: ""
        if (head !in ALLOWED_PICO_COMMAND_HEADS) {
            return "Comando '$head' fora do catálogo SSOT PICO_COMMAND_IDS."
        }
        val (hexOk, decoded) = decodeTunnelPayloadResult(head, trimmed)
        if (!hexOk) {
            return "Payload hexadecimal inválido em '$head'."
        }
        if (touchesLethalMmioText(upper) || (decoded != null && touchesLethalMmioText(decoded.uppercase()))) {
            return "Registrador MMIO letal AM34 (0xC000100C / 0xDC0F0000) bloqueado permanentemente."
        }
        val isSectorPatch = head == "SECTOR" && words.getOrNull(1) == "PATCH"
        if ((head == "FAST_WRITE" || head == "FAST_ERASE" || isSectorPatch) &&
            !words.contains("CONFIRM_UPPER_NOR")
        ) {
            return "'$head' requer token explícito CONFIRM_UPPER_NOR."
        }
        val iplSectorRegex = Regex("^SA([0-9]|10)$")
        val targets = listOfNotNull(trimmed, decoded)
        for (text in targets) {
            val writeIntent = textHasWriteIntent(text) || isSectorPatch
            if (!writeIntent) continue
            val tokens = text.split(Regex("[\\s,;:=()\\[\\]<>#\"]+")).filter { it.isNotEmpty() }
            for ((idx, tok) in tokens.withIndex()) {
                val upTok = tok.trim().replace("_", "").uppercase()
                if (iplSectorRegex.matches(upTok)) {
                    return "Gravação em setor IPL crítico $upTok bloqueada (E05)."
                }
                val addr = parseTokenAddrForPolicy(tok) ?: continue
                val span = parseSpanOrDefault(tokens.getOrNull(idx + 1))
                if (touchesCs0AliasOrStraddle(addr, span)) {
                    return "Acesso CS0 alias mirror / straddle bloqueado (E05)."
                }
                if (touchesCriticalIplSpan(addr, span)) {
                    return "Gravação em zona IPL crítica SA0..SA10 bloqueada (E05)."
                }
            }
        }
        return null
    }

    fun commandRequiresNativeNonce(trimmed: String, decoded: String?): Boolean {
        val words = trimmed.uppercase().split(Regex("\\s+")).filter { it.isNotEmpty() }
        val head = words.firstOrNull() ?: ""
        val arg1 = words.getOrNull(1)
        if (head in setOf(
                "FAST_WRITE", "FAST_ERASE", "ERASE", "WRITEMEM", "JOB", "SURG",
                "BLE_NOR_AUTH", "BOOTSEL", "PROBE_CFG", "GDB", "BRIDGE", "BREAK_IN",
                "BOOT_PROFILE", "RESET", "ENGAGE"
            )
        ) {
            return true
        }
        return when (head) {
            "VAULT" -> arg1 != null && arg1 !in setOf("STATUS", "LIST", "VERIFY", "DUMP")
            "EEPROM" -> arg1 == null || arg1 !in setOf("INFO", "READ")
            "PAYLOAD" -> arg1 != null && arg1 !in setOf("LIST", "INFO", "SHOW")
            "RECIPE" -> arg1 != null && arg1 !in setOf("STATUS", "LIST", "INFO")
            "SECTOR" -> arg1 == "PATCH"
            "BLACKBOX" -> words.drop(1).any { it == "CLEAR" || it == "SNAP" }
            "JIGPIN" -> words.drop(1).any { it == "LOW" }
            "UARTSEND", "UARTTXHEX", "WAITTX", "PANARSP", "DIAGWATCH" -> {
                val rawBody = trimmed.substring(head.length).trimStart()
                val inner = if (rawBody.uppercase().startsWith("LOW:")) rawBody.substring(4).trimStart() else rawBody
                textHasWriteIntent(inner) || (decoded != null && textHasWriteIntent(decoded))
            }
            else -> false
        }
    }

    fun isWireReplyComplete(text: String): Boolean {
        val trimmedEnd = text.trimEnd()
        if (trimmedEnd.isEmpty()) return false
        if (trimmedEnd.endsWith("PICO>") || trimmedEnd.endsWith("PANADIGA>") || trimmedEnd.endsWith("P7501>")) return true
        if (!text.endsWith("\n") && !text.endsWith("\r")) return false
        val lines = text.lines()
        if (lines.any {
                val t = it.trimStart()
                t.startsWith("@PICO_RES ") || t.startsWith("@P7501_RES ")
            }) {
            return true
        }
        val hasStructuredFrames = lines.any { line ->
            val t = line.trimStart()
            t.startsWith("@PICO_") || t.startsWith("@P7501_") || t.startsWith("@PROG ") || t.startsWith("@EVT ")
        }
        if (hasStructuredFrames) return false
        return lines.any { line ->
            val t = line.trim()
            t == "PONG" || LEGACY_CLI_STATUS_REGEX.containsMatchIn(t)
        }
    }
}
