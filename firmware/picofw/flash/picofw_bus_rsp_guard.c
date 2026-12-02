/**
 * @file picofw_bus_rsp_guard.c
 * @brief Embedded GDB RSP frame policy validator for `UARTSEND`/`BRIDGE` TX payloads.
 *
 * Validates `$m`/`$x` reads against lethal AM34 MMIO (`0xC000100C`, `0xDC0F0000`) and
 * `$M`/`$X`/`vFlashErase:`/`vFlashWrite:` writes against SA0..SA10 IPL, CS0 alias mirrors,
 * 32-bit wraparound, and Flash-capacity-specific NVRAM windows.
 *
 * @standard ISO/IEC 9899:2011 (C11)
 */

#include "flash/picofw_bus_policy.h"
#include "flash/picofw_bus_tx_guard_internal.h"
#include "flash/picofw_flash.h"
#include "common/picofw_hex.h"

#include <string.h>

static char rsp_ascii_upper(uint8_t c) {
    return (c >= (uint8_t)'a' && c <= (uint8_t)'z') ? (char)(c - ('a' - 'A')) : (char)c;
}

static bool rsp_deny(picofw_bus_deny_t *out_reason, picofw_bus_deny_t reason) {
    if (out_reason != NULL) {
        *out_reason = reason;
    }
    return false;
}

static size_t bus_parse_hex_u32_slice(
    const uint8_t *buf,
    size_t len,
    size_t start,
    uint32_t *out_val
) {
    size_t pos = start;
    uint32_t val = 0u;
    size_t total_digits = 0u;
    while (pos < len) {
        const int nib = picofw_hex_char_to_nibble((char)buf[pos]);
        if (nib < 0) {
            break;
        }
        if (total_digits >= 8u) {
            return 0u;
        }
        ++total_digits;
        val = (val << 4) | (uint32_t)nib;
        ++pos;
    }
    if (total_digits == 0u) {
        return 0u;
    }
    *out_val = val;
    return pos - start;
}

static bool bus_payload_matches_ci_at(
    const uint8_t *buf,
    size_t len,
    size_t pos,
    const char *lit
) {
    for (size_t i = 0u; lit[i] != '\0'; ++i) {
        if ((pos + i) >= len) {
            return false;
        }
        if (rsp_ascii_upper(buf[pos + i]) != rsp_ascii_upper((uint8_t)lit[i])) {
            return false;
        }
    }
    return true;
}

static size_t count_vflash_unescaped_bytes(const uint8_t *payload, size_t len, size_t start) {
    size_t count = 0u;
    for (size_t d = start; (d < len) && (payload[d] != (uint8_t)'#'); ++d) {
        if (payload[d] == (uint8_t)0x7Du) {
            if (((d + 1u) < len) && (payload[d + 1u] != (uint8_t)'#')) {
                ++d;
            }
        }
        ++count;
    }
    return count;
}

bool picofw_bus_check_rsp_packets(
    const uint8_t *payload,
    size_t len,
    picofw_bus_deny_t *out_reason
) {
    const picofw_session_ctx_t *sess = picofw_session_default_ctx();
    const uint32_t flash_bytes = picofw_flash_get_active_size();
    const bool upper_ok = picofw_flash_is_upper_nor_unlocked();

    for (size_t i = 0u; i < len; ++i) {
        if ((payload[i] != (uint8_t)'$') || ((i + 1u) >= len)) {
            continue;
        }
        size_t pos = i + 1u;
        bool is_read = false;
        bool is_erase = false;
        bool is_vflash_write = false;
        if ((payload[pos] == (uint8_t)'m') || (payload[pos] == (uint8_t)'x')) {
            is_read = true;
            pos += 1u;
        } else if ((payload[pos] == (uint8_t)'M') || (payload[pos] == (uint8_t)'X')) {
            pos += 1u;
        } else if (bus_payload_matches_ci_at(payload, len, pos, "vFlashErase:")) {
            is_erase = true;
            pos += strlen("vFlashErase:");
        } else if (bus_payload_matches_ci_at(payload, len, pos, "vFlashWrite:")) {
            is_vflash_write = true;
            pos += strlen("vFlashWrite:");
        } else {
            continue;
        }

        uint32_t addr = 0u;
        const size_t consumed = bus_parse_hex_u32_slice(payload, len, pos, &addr);
        if (consumed == 0u) {
            /* Fail closed for BOTH read and write RSP packets (blocks 9+ digit `$m` smuggling). */
            return rsp_deny(out_reason, PICOFW_BUS_DENY_PROTECTED_RO);
        }
        pos += consumed;

        uint32_t span = 4u;
        if (is_vflash_write) {
            if ((pos < len) && (payload[pos] == (uint8_t)':')) {
                const size_t nbytes = count_vflash_unescaped_bytes(payload, len, pos + 1u);
                span = (nbytes > 0u) ? (uint32_t)nbytes : 1u;
            } else {
                return rsp_deny(out_reason, PICOFW_BUS_DENY_PROTECTED_RO);
            }
        } else if ((pos < len) && (payload[pos] == (uint8_t)',')) {
            uint32_t parsed_len = 0u;
            const size_t len_chars = bus_parse_hex_u32_slice(payload, len, pos + 1u, &parsed_len);
            if ((len_chars == 0u) || (parsed_len == 0u)) {
                return rsp_deny(out_reason, PICOFW_BUS_DENY_PROTECTED_RO);
            }
            span = parsed_len;
        }

        if (picofw_bus_span_wraps_u32(addr, (size_t)span)) {
            return rsp_deny(out_reason, PICOFW_BUS_DENY_CS0_MIRROR);
        }

        const picofw_bus_deny_t deny = is_read
            ? (picofw_bus_is_lethal_mmio_range(addr, (size_t)span)
                   ? PICOFW_BUS_DENY_LETHAL_MMIO
                   : PICOFW_BUS_ALLOW)
            : picofw_bus_check_access(sess, flash_bytes, addr, (size_t)span, true, is_erase, upper_ok);
        if (deny != PICOFW_BUS_ALLOW) {
            return rsp_deny(out_reason, deny);
        }
    }
    return true;
}
