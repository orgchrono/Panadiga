/**
 * @file picofw_bus_tx_guard.c
 * @brief Fail-closed UART TX payload & buffered `BRIDGE-POLICY` filter (`A01` / `S04`).
 *
 * Extracted from `picofw_bus_policy.c` to enforce modular boundaries (<350 LOC),
 * block 9-digit hex MMIO bypasses, measure real `vFlashWrite:` byte spans, handle
 * compact `PANAMON1>` verbs, and buffer lines/RSP packets before SC0 emission.
 *
 * @standard ISO/IEC 9899:2011 (C11)
 */

#include "flash/picofw_bus_policy.h"
#include "flash/picofw_bus_tx_guard_internal.h"
#include "flash/picofw_flash.h"
#include "hal/picofw_wireless_codec.h"
#include "common/picofw_hex.h"

#include <string.h>

static bool bus_deny(picofw_bus_deny_t *out_reason, picofw_bus_deny_t reason) {
    if (out_reason != NULL) {
        *out_reason = reason;
    }
    return false;
}

static bool bus_is_delim_char(uint8_t c) {
    return (c <= 0x20u) || (c == (uint8_t)',') || (c == (uint8_t)';') || (c == (uint8_t)'=') ||
           (c == (uint8_t)':') || (c == (uint8_t)'(') || (c == (uint8_t)')') ||
           (c == (uint8_t)'[') || (c == (uint8_t)']') || (c == (uint8_t)'<') ||
           (c == (uint8_t)'>') || (c == (uint8_t)'#') || (c == (uint8_t)'"');
}

static const char *const k_write_verbs[] = {
    "FAST_WRITE", "FAST_ERASE", "WRITEMEM", "MEMSET", "WRITE",
    "PATCH", "ERASE", "FLASH", "POKE", "MEMW", "PROG", "BURN",
    "MW", "MB", "MH", "WB", "WH", "WW", "PW", "PB", "PH", "PO", "EW", "SW",
    "W", "P", "E", "F", "J", "U"
};

static bool bus_token_is_write_verb(const char *tok) {
    for (size_t i = 0u; i < (sizeof(k_write_verbs) / sizeof(k_write_verbs[0])); ++i) {
        if (picofw_ascii_ieq(tok, k_write_verbs[i])) {
            return true;
        }
    }
    return false;
}

static bool bus_token_is_erase_verb(const char *tok) {
    return picofw_ascii_ieq(tok, "FAST_ERASE") || picofw_ascii_ieq(tok, "ERASE") ||
           picofw_ascii_ieq(tok, "E") || picofw_ascii_ieq(tok, "EW");
}

static bool bus_token_is_span_write_verb(const char *tok) {
    return picofw_ascii_ieq(tok, "FAST_WRITE") || picofw_ascii_ieq(tok, "FAST_ERASE") ||
           picofw_ascii_ieq(tok, "WRITEMEM") || picofw_ascii_ieq(tok, "MEMSET") ||
           picofw_ascii_ieq(tok, "WRITE") || picofw_ascii_ieq(tok, "PATCH") ||
           picofw_ascii_ieq(tok, "ERASE") || picofw_ascii_ieq(tok, "FLASH") ||
           picofw_ascii_ieq(tok, "PROG") || picofw_ascii_ieq(tok, "BURN") ||
           picofw_ascii_ieq(tok, "F") || picofw_ascii_ieq(tok, "E") ||
           picofw_ascii_ieq(tok, "EW");
}

static bool bus_token_is_dump_read_verb(const char *tok, uint32_t *out_default_span) {
    if (picofw_ascii_ieq(tok, "MD") || picofw_ascii_ieq(tok, "RD") ||
        picofw_ascii_ieq(tok, "D")) {
        if (out_default_span != NULL) {
            *out_default_span = 256u;
        }
        return true;
    }
    if (picofw_ascii_ieq(tok, "R") || picofw_ascii_ieq(tok, "M")) {
        if (out_default_span != NULL) {
            *out_default_span = 4u;
        }
        return true;
    }
    return false;
}

static bool bus_parse_hex_u32_core(
    const char *p,
    uint32_t *out_val,
    size_t *out_digits,
    bool *out_overflow)
{
    size_t digits = 0u;
    uint32_t val = 0u;
    for (; *p != '\0'; ++p) {
        if (*p == '_') {
            continue;
        }
        const int nib = picofw_hex_char_to_nibble(*p);
        if (nib < 0) {
            return false;
        }
        if (digits >= 8u) {
            if (out_overflow != NULL) {
                *out_overflow = true;
            }
            return false;
        }
        ++digits;
        val = (val << 4) | (uint32_t)nib;
    }
    *out_val = val;
    *out_digits = digits;
    return true;
}

static bool bus_token_parse_hex_span(const char *tok, uint32_t *out_span, bool *out_overflow) {
    if (out_overflow != NULL) {
        *out_overflow = false;
    }
    const char *p = tok;
    if ((p[0] == '0') && ((p[1] == 'x') || (p[1] == 'X'))) {
        p += 2;
    }
    size_t digits = 0u;
    uint32_t val = 0u;
    if (!bus_parse_hex_u32_core(p, &val, &digits, out_overflow) || (digits == 0u)) {
        return false;
    }
    *out_span = (val > 0u) ? val : 1u;
    return true;
}

static bool bus_token_parse_am34_addr(const char *tok, uint32_t *out_addr, bool *out_overflow) {
    if (out_overflow != NULL) {
        *out_overflow = false;
    }
    const char *p = tok;
    if (p[0] == '$') {
        ++p;
    } else if ((p[0] == '0') && ((p[1] == 'x') || (p[1] == 'X'))) {
        p += 2;
    }
    size_t total_digits = 0u;
    uint32_t addr = 0u;
    if (!bus_parse_hex_u32_core(p, &addr, &total_digits, out_overflow) || (total_digits < 7u)) {
        return false;
    }
    *out_addr = addr;
    return true;
}

static bool bus_try_split_compact_verb_addr(
    const char *tok,
    bool *out_is_write,
    bool *out_is_erase,
    bool *out_is_span_write,
    bool *out_is_dump_read,
    uint32_t *out_default_span,
    uint32_t *out_addr,
    bool *out_overflow
) {
    *out_is_erase = false;
    *out_is_span_write = false;
    *out_is_dump_read = false;
    *out_default_span = 4u;
    const size_t tlen = strlen(tok);
    for (size_t i = 0u; i < (sizeof(k_write_verbs) / sizeof(k_write_verbs[0])); ++i) {
        const size_t vlen = strlen(k_write_verbs[i]);
        if ((tlen > vlen) && picofw_ascii_iprefix(tok, k_write_verbs[i])) {
            if (bus_token_parse_am34_addr(tok + vlen, out_addr, out_overflow) || *out_overflow) {
                *out_is_write = true;
                *out_is_erase = bus_token_is_erase_verb(k_write_verbs[i]);
                *out_is_span_write = bus_token_is_span_write_verb(k_write_verbs[i]);
                return true;
            }
        }
    }
    static const char *const k_read_prefixes[] = { "MD", "RD", "D", "M", "R" };
    for (size_t i = 0u; i < (sizeof(k_read_prefixes) / sizeof(k_read_prefixes[0])); ++i) {
        const size_t plen = strlen(k_read_prefixes[i]);
        if ((tlen > plen) && picofw_ascii_iprefix(tok, k_read_prefixes[i])) {
            if (bus_token_parse_am34_addr(tok + plen, out_addr, out_overflow) || *out_overflow) {
                *out_is_write = false;
                *out_is_dump_read = true;
                *out_default_span = (plen == 2u) ? 256u : 4u;
                return true;
            }
        }
    }
    return false;
}

bool picofw_bus_check_uart_tx_payload(
    const uint8_t *payload,
    size_t len,
    bool is_bridge_stream,
    picofw_bus_deny_t *out_reason
) {
    if (out_reason != NULL) {
        *out_reason = PICOFW_BUS_ALLOW;
    }
    if ((payload == NULL) || (len == 0u)) {
        return true;
    }
    (void)is_bridge_stream;

    if (!picofw_bus_check_rsp_packets(payload, len, out_reason)) {
        return false;
    }

    bool has_write_intent = false;
    bool has_target_write_verb = false;
    bool has_erase_intent = false;
    bool expect_space_span = false;
    bool pending_addr_takes_space_span = false;
    bool saw_u_verb = false;
    bool saw_u_unlock_tok = false;
    bool saw_u_lock_tok = false;
    bool expect_dump_addr = false;
    uint32_t pending_dump_default = 4u;
    bool expect_len_for_last_addr = false;
    uint32_t pending_len_default = 4u;
    uint32_t addrs[16] = {0};
    uint32_t spans[16] = {0};
    size_t addr_count = 0u;

    size_t pos = 0u;
    bool prev_delim_comma = false;
    while (pos < len) {
        while ((pos < len) && bus_is_delim_char(payload[pos])) {
            if (payload[pos] == (uint8_t)',') {
                prev_delim_comma = true;
            }
            ++pos;
        }
        if (pos >= len) {
            break;
        }
        char tok[48];
        size_t tlen = 0u;
        while ((pos < len) && !bus_is_delim_char(payload[pos])) {
            if ((tlen + 1u) < sizeof(tok)) {
                tok[tlen++] = (char)payload[pos];
            }
            ++pos;
        }
        tok[tlen] = '\0';

        if (bus_token_is_write_verb(tok)) {
            has_write_intent = true;
            if (bus_token_is_erase_verb(tok)) {
                has_erase_intent = true;
            }
            if (picofw_ascii_ieq(tok, "U")) {
                saw_u_verb = true;
            } else {
                has_target_write_verb = true;
            }
            expect_space_span = bus_token_is_span_write_verb(tok);
            expect_dump_addr = false;
            expect_len_for_last_addr = false;
            pending_addr_takes_space_span = false;
            prev_delim_comma = false;
            continue;
        }

        if (saw_u_verb) {
            if (picofw_ascii_ieq(tok, "CONFIRM_UPPER_NOR") || picofw_ascii_ieq(tok, "UNLOCK")) {
                saw_u_unlock_tok = true;
            } else if (picofw_ascii_ieq(tok, "LOCK")) {
                saw_u_lock_tok = true;
            }
        }

        uint32_t read_default = 4u;
        if (bus_token_is_dump_read_verb(tok, &read_default)) {
            expect_dump_addr = true;
            expect_space_span = false;
            pending_dump_default = read_default;
            expect_len_for_last_addr = false;
            pending_addr_takes_space_span = false;
            prev_delim_comma = false;
            continue;
        }

        if (expect_len_for_last_addr && (addr_count > 0u) &&
            (prev_delim_comma || (pending_len_default > 4u) || pending_addr_takes_space_span)) {
            uint32_t explicit_span = 0u;
            bool span_overflow = false;
            if (bus_token_parse_hex_span(tok, &explicit_span, &span_overflow)) {
                const uint32_t last_addr = addrs[addr_count - 1u];
                if (picofw_bus_span_wraps_u32(last_addr, (size_t)explicit_span)) {
                    return bus_deny(out_reason, PICOFW_BUS_DENY_CS0_MIRROR);
                }
                if (picofw_bus_is_lethal_mmio_range(last_addr, (size_t)explicit_span)) {
                    return bus_deny(out_reason, PICOFW_BUS_DENY_LETHAL_MMIO);
                }
                spans[addr_count - 1u] = explicit_span;
                expect_len_for_last_addr = false;
                pending_addr_takes_space_span = false;
                prev_delim_comma = false;
                continue;
            }
            if (span_overflow) {
                return bus_deny(out_reason, PICOFW_BUS_DENY_CS0_MIRROR);
            }
            /* Conservative fallback for multi-byte dump verb missing explicit length */
            if (picofw_bus_is_lethal_mmio_range(
                    addrs[addr_count - 1u], (size_t)pending_len_default)) {
                return bus_deny(out_reason, PICOFW_BUS_DENY_LETHAL_MMIO);
            }
            spans[addr_count - 1u] = pending_len_default;
            expect_len_for_last_addr = false;
            pending_addr_takes_space_span = false;
        } else if (expect_len_for_last_addr && prev_delim_comma && (addr_count > 0u)) {
            if (picofw_bus_is_lethal_mmio_range(addrs[addr_count - 1u], 256u)) {
                return bus_deny(out_reason, PICOFW_BUS_DENY_LETHAL_MMIO);
            }
            expect_len_for_last_addr = false;
            pending_addr_takes_space_span = false;
        }

        uint32_t addr = 0u;
        bool compact_write = false;
        bool compact_erase = false;
        bool compact_span_write = false;
        bool compact_dump_read = false;
        uint32_t compact_default_span = 4u;
        bool overflow = false;
        bool parsed = bus_token_parse_am34_addr(tok, &addr, &overflow);
        bool is_dump_addr = parsed && expect_dump_addr;
        uint32_t addr_default_span = is_dump_addr ? pending_dump_default : 4u;
        bool takes_space_span = parsed && (is_dump_addr || expect_space_span);
        expect_dump_addr = false;
        expect_space_span = false;
        if (!parsed && !overflow &&
            bus_try_split_compact_verb_addr(
                tok, &compact_write, &compact_erase, &compact_span_write, &compact_dump_read,
                &compact_default_span, &addr, &overflow)) {
            parsed = !overflow;
            if (compact_write) {
                has_write_intent = true;
                has_target_write_verb = true;
            }
            if (compact_erase) {
                has_erase_intent = true;
            }
            if (compact_dump_read) {
                is_dump_addr = true;
                addr_default_span = compact_default_span;
            } else if (compact_span_write) {
                takes_space_span = true;
            }
        }
        prev_delim_comma = false;
        if (overflow) {
            return bus_deny(out_reason, PICOFW_BUS_DENY_CS0_MIRROR);
        }
        if (parsed) {
            if (picofw_bus_is_lethal_mmio_range(addr, 4u)) {
                return bus_deny(out_reason, PICOFW_BUS_DENY_LETHAL_MMIO);
            }
            if (addr_count >= (sizeof(addrs) / sizeof(addrs[0]))) {
                return bus_deny(out_reason, PICOFW_BUS_DENY_PROTECTED_RO);
            }
            addrs[addr_count] = addr;
            spans[addr_count] = 4u;
            ++addr_count;
            expect_len_for_last_addr = is_dump_addr || has_write_intent;
            pending_len_default = is_dump_addr ? addr_default_span : 4u;
            pending_addr_takes_space_span = takes_space_span;
        }
    }

    if (expect_len_for_last_addr && (addr_count > 0u)) {
        const uint32_t last_addr = addrs[addr_count - 1u];
        const uint32_t conservative = (prev_delim_comma && (pending_len_default < 256u))
                                            ? 256u
                                            : pending_len_default;
        if (picofw_bus_is_lethal_mmio_range(last_addr, (size_t)conservative)) {
            return bus_deny(out_reason, PICOFW_BUS_DENY_LETHAL_MMIO);
        }
        if (conservative > spans[addr_count - 1u]) {
            spans[addr_count - 1u] = conservative;
        }
    }

    const picofw_session_ctx_t *sess = picofw_session_default_ctx();
    const uint32_t flash_bytes = picofw_flash_get_active_size();
    const bool upper_ok = picofw_flash_is_upper_nor_unlocked();
    const bool f14_ok = picofw_wireless_nor_write_allowed(picofw_wireless_global_state());

    if (saw_u_verb && (saw_u_unlock_tok || (!saw_u_lock_tok && (addr_count == 0u)))) {
        if (!f14_ok) {
            return bus_deny(out_reason, PICOFW_BUS_DENY_WIRELESS_F14);
        }
        if (!upper_ok) {
            return bus_deny(out_reason, PICOFW_BUS_DENY_UPPER_LOCKED);
        }
        if (!saw_u_unlock_tok) {
            return bus_deny(out_reason, PICOFW_BUS_DENY_PROTECTED_RO);
        }
    }

    if (has_target_write_verb && (addr_count == 0u)) {
        if (!f14_ok) {
            return bus_deny(out_reason, PICOFW_BUS_DENY_WIRELESS_F14);
        }
        return bus_deny(out_reason, upper_ok ? PICOFW_BUS_DENY_PROTECTED_RO : PICOFW_BUS_DENY_UPPER_LOCKED);
    }

    if (has_write_intent) {
        for (size_t i = 0u; i < addr_count; ++i) {
            const picofw_bus_deny_t deny = picofw_bus_check_access(
                sess, flash_bytes, addrs[i], (size_t)spans[i], true, has_erase_intent, upper_ok
            );
            if (deny != PICOFW_BUS_ALLOW) {
                return bus_deny(out_reason, deny);
            }
        }
    }
    return true;
}
