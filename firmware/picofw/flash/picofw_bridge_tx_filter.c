/**
 * @file picofw_bridge_tx_filter.c
 * @brief Stateful Fail-Closed `BRIDGE-POLICY` UART TX Stream Filter.
 *
 * Extracted from `picofw_bus_tx_guard.c` to respect modular boundaries (<350 LOC) and
 * guarantee fail-closed un-wedged recovery when a stray `$` or newline-terminated line
 * interrupts GDB RSP framing in `BRIDGE` mode.
 *
 * @standard ISO/IEC 9899:2011 (C11)
 */

#include "flash/picofw_bus_policy.h"

#include <string.h>

static void reset_rsp_frame_state(picofw_bridge_tx_filter_t *f) {
    f->in_rsp = false;
    f->rsp_len = 0u;
    f->rsp_hash_tail = 0u;
    f->rsp_escaped = false;
    f->rsp_hash_seen = false;
    f->rsp_overflow = false;
}

void picofw_bridge_tx_filter_init(picofw_bridge_tx_filter_t *f) {
    if (f != NULL) {
        memset(f, 0, sizeof(*f));
    }
}

picofw_bridge_filter_action_t picofw_bridge_tx_filter_feed(
    picofw_bridge_tx_filter_t *f,
    uint8_t b,
    uint8_t *out_buf,
    size_t out_cap,
    size_t *out_len,
    picofw_bus_deny_t *out_reason
) {
    if (out_len != NULL) {
        *out_len = 0u;
    }
    if (out_reason != NULL) {
        *out_reason = PICOFW_BUS_ALLOW;
    }
    if ((f == NULL) || (out_buf == NULL) || (out_len == NULL) || (out_cap == 0u)) {
        return PICOFW_BRIDGE_ACT_BLOCKED;
    }

    /* Enter GDB RSP framing only at line start (`$` mid-line stays inside line_buf). */
    const bool start_rsp = (!f->in_rsp) && (f->line_len == 0u) && !f->line_overflow && (b == (uint8_t)'$');
    if (f->in_rsp || start_rsp) {
        if (!f->in_rsp) {
            reset_rsp_frame_state(f);
            f->in_rsp = true;
        }
        if ((b == (uint8_t)'\r') || (b == (uint8_t)'\n')) {
            /* Raw CR/LF inside `$...` fails closed AND resets RSP state so `$807F0000\r` never wedges BRIDGE. */
            reset_rsp_frame_state(f);
            f->line_len = 0u;
            f->line_overflow = false;
            if (out_reason != NULL) {
                *out_reason = PICOFW_BUS_DENY_PROTECTED_RO;
            }
            return PICOFW_BRIDGE_ACT_BLOCKED;
        }

        if (f->rsp_len < sizeof(f->rsp_buf)) {
            f->rsp_buf[f->rsp_len++] = b;
        } else {
            f->rsp_overflow = true;
        }

        if (f->rsp_hash_seen) {
            if (f->rsp_hash_tail > 0u) {
                --f->rsp_hash_tail;
            }
            f->rsp_escaped = false;
        } else if (f->rsp_escaped) {
            f->rsp_escaped = false;
        } else if (b == 0x7Du) {
            f->rsp_escaped = true;
        } else if (b == (uint8_t)'#') {
            f->rsp_hash_seen = true;
            f->rsp_hash_tail = 2u;
        }

        const bool rsp_done = f->rsp_hash_seen && (f->rsp_hash_tail == 0u);
        if (!rsp_done) {
            return PICOFW_BRIDGE_ACT_HOLD;
        }
        const bool ovf = f->rsp_overflow || (f->rsp_len > out_cap);
        const size_t flen = f->rsp_len;
        reset_rsp_frame_state(f);
        if (ovf) {
            if (out_reason != NULL) {
                *out_reason = PICOFW_BUS_DENY_PROTECTED_RO;
            }
            return PICOFW_BRIDGE_ACT_BLOCKED;
        }
        if (picofw_bus_check_uart_tx_payload(f->rsp_buf, flen, true, out_reason)) {
            memcpy(out_buf, f->rsp_buf, flen);
            *out_len = flen;
            return PICOFW_BRIDGE_ACT_FORWARD;
        }
        return PICOFW_BRIDGE_ACT_BLOCKED;
    }

    if ((f->line_len == 0u) && !f->line_overflow &&
        ((b == (uint8_t)'+') || (b == (uint8_t)'-') || (b == 0x03u))) {
        out_buf[0] = b;
        *out_len = 1u;
        return PICOFW_BRIDGE_ACT_PASS_CTL;
    }

    if ((b == (uint8_t)'\r') || (b == (uint8_t)'\n')) {
        const size_t llen = f->line_len;
        const bool ovf = f->line_overflow || ((llen + 1u) > out_cap);
        f->line_len = 0u;
        f->line_overflow = false;
        if (ovf) {
            if (out_reason != NULL) {
                *out_reason = PICOFW_BUS_DENY_PROTECTED_RO;
            }
            return PICOFW_BRIDGE_ACT_BLOCKED;
        }
        if (!picofw_bus_check_uart_tx_payload(f->line_buf, llen, true, out_reason)) {
            return PICOFW_BRIDGE_ACT_BLOCKED;
        }
        if (llen > 0u) {
            memcpy(out_buf, f->line_buf, llen);
        }
        out_buf[llen] = b;
        *out_len = llen + 1u;
        return PICOFW_BRIDGE_ACT_FORWARD;
    }

    if ((b == 0x08u) || (b == 0x7Fu)) {
        if ((f->line_len > 0u) && !f->line_overflow) {
            --f->line_len;
        }
        return PICOFW_BRIDGE_ACT_HOLD;
    }
    if (b == 0x15u) {
        f->line_len = 0u;
        f->line_overflow = false;
        return PICOFW_BRIDGE_ACT_HOLD;
    }
    if (f->line_len < (sizeof(f->line_buf) - 1u)) {
        f->line_buf[f->line_len++] = b;
    } else {
        f->line_overflow = true;
    }
    return PICOFW_BRIDGE_ACT_HOLD;
}
