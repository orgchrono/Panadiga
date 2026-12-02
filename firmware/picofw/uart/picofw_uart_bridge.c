/**
 * @file picofw_uart_bridge.c
 * @brief Fail-closed full-duplex USB CDC <-> P7501 SC0 PIO1 UART passthrough (`BRIDGE`).
 *
 * @standard ISO/IEC 9899:2011 (C11)
 */

#include "uart/picofw_uart_tx.h"

#include "cli/picofw_cli.h"
#include "cli/picofw_cli_sys.h"
#include "flash/picofw_bus_policy.h"
#include "hal/picofw_hw.h"
#include "hal/picofw_led.h"
#include "hal/picofw_usb_dual_cdc.h"
#include "hal/picofw_watchdog.h"
#include "picofw_types.h"
#include "uart/picofw_uart_codec.h"
#include "uart/picofw_uart_pio_engine.h"

#include "hardware/gpio.h"
#include "pico/stdlib.h"
#include "pico/time.h"

#include <inttypes.h>
#include <stdio.h>

typedef struct bridge_usb_ring {
    uint8_t buf[256];
    size_t head;
    size_t tail;
    size_t count;
    uint32_t rx_count;
} bridge_usb_ring_t;

static bool bridge_flush_usb_ring(bridge_usb_ring_t *r) {
    if (r->count == 0u) {
        return false;
    }
    while (r->count > 0u) {
        putchar_raw((int)r->buf[r->tail]);
        r->tail = (r->tail + 1u) % sizeof(r->buf);
        --r->count;
    }
    fflush(stdout);
    return true;
}

static void bridge_push_usb_rx_byte(void *raw_ctx, uint8_t rx_byte) {
    bridge_usb_ring_t *r = (bridge_usb_ring_t *)raw_ctx;
    picofw_usb_mirror_rx_byte(rx_byte);
    if (r->count >= sizeof(r->buf)) {
        (void)bridge_flush_usb_ring(r);
    }
    r->buf[r->head] = rx_byte;
    r->head = (r->head + 1u) % sizeof(r->buf);
    ++r->count;
    ++r->rx_count;
}

static void bridge_drain_pio_rx(bridge_usb_ring_t *r) {
    uint8_t rx_byte = 0u;
    for (uint32_t i = 0u; (i < 4096u) && picofw_pio_pop_rx_byte(&rx_byte); ++i) {
        if ((i & 63u) == 63u) {
            picofw_wdt_kick();
        }
        bridge_push_usb_rx_byte(r, rx_byte);
    }
}

static void bridge_tx_duplex(
    bridge_usb_ring_t *r,
    const uint8_t *batch,
    size_t len,
    uint32_t *io_tx_count
) {
    if (len == 1u) {
        picofw_pio_tx_bytes_duplex(batch, 1u, false, true, bridge_push_usb_rx_byte, r);
        *io_tx_count += 1u;
    } else {
        for (size_t k = 0u; k < len; ++k) {
            picofw_wdt_kick();
            picofw_pio_tx_bytes_duplex(&batch[k], 1u, false, true, bridge_push_usb_rx_byte, r);
            *io_tx_count += 1u;
            if ((k + 1u) < len) {
                sleep_us(150u);
                bridge_drain_pio_rx(r);
            }
        }
    }
    (void)bridge_flush_usb_ring(r);
}

static picofw_bridge_tx_filter_t s_bridge_pol;
static uint8_t s_bridge_tx_frame[PICOFW_BRIDGE_RSP_CAP];

static void bridge_filter_tx_byte(
    bridge_usb_ring_t *r,
    uint8_t b,
    uint32_t *io_tx_count
) {
    size_t out_len = 0u;
    picofw_bus_deny_t deny = PICOFW_BUS_ALLOW;
    const picofw_bridge_filter_action_t act = picofw_bridge_tx_filter_feed(
        &s_bridge_pol, b, s_bridge_tx_frame, sizeof(s_bridge_tx_frame), &out_len, &deny
    );
    if ((act == PICOFW_BRIDGE_ACT_FORWARD) || (act == PICOFW_BRIDGE_ACT_PASS_CTL)) {
        if (out_len > 0u) {
            bridge_tx_duplex(r, s_bridge_tx_frame, out_len, io_tx_count);
        }
    } else if (act == PICOFW_BRIDGE_ACT_BLOCKED) {
        printf("\r\n[BRIDGE-POLICY] BLOCKED (%s)\r\n", picofw_bus_deny_name(deny));
        fflush(stdout);
    }
}

void picofw_cmd_bridge(const char *arg) {
    picofw_bridge_tx_filter_init(&s_bridge_pol);
    if (!picofw_probe_dispatch_event(PICOFW_EV_BRIDGE_ENTER, true)) {
        picofw_cli_set_result("ERR", picofw_hw_is_nsw5v_fault_latched() ? "EDROPOUT" : "EOFFLINE");
        printf("BRIDGE: ERROR (reason=%s)\n",
               picofw_hw_is_nsw5v_fault_latched() ? "NSW5V_DROPOUT" : "TARGET_UNPOWERED");
        return;
    }

    const uint32_t orig_baud = picofw_pio_get_baud();
    picofw_bridge_spec_t spec;
    picofw_parse_bridge_args(arg, orig_baud, &spec);
    (void)picofw_pio_set_baud(spec.baud);

    printf("[BRIDGE] USB CDC <-> P7501 SC0 %" PRIu32 " %s ctrl=%s active (exit: send '~~~' or unplug USB).\n",
           picofw_pio_get_baud(),
           picofw_framing_name(picofw_pio_get_framing()),
           spec.log_ctrl_edges ? "ON" : "OFF");
    fflush(stdout);

    picofw_wdt_set_stage(PICOFW_WDT_STAGE_BRIDGE);
    picofw_led_set_auto_mode(LED_MODE_GDB_RSP);
    picofw_pio_begin_rx_session_ex(spec.boot_action, spec.jig_hold_ms);

    const uint64_t t0_us = time_us_64();
    uint8_t prev_ctrl3 = (uint8_t)((gpio_get_all() >> P7501_PIN_NSW5V) & 0x07u);
    uint32_t ctrl_edges = 0u;
    bridge_usb_ring_t usb_ring = {0};
    uint32_t tx_count = 0u;
    uint32_t ferr_count = 0u;
    uint8_t tilde_run = 0u;
    uint64_t last_tx_char_us = 0ULL;
    uint64_t tilde_first_us = 0ULL;
    bool exit_requested = false;
    bool dropout_abort = false;
    absolute_time_t disconnect_deadline = at_the_end_of_time;
    bool counting_disconnect = false;

    while (!exit_requested) {
        picofw_wdt_kick();
        if (picofw_hw_is_nsw5v_fault_latched() || !picofw_hw_is_nsw5v_high()) {
            dropout_abort = true;
            break;
        }
        (void)picofw_pio_poll_sw_uart_release();
        if (picofw_pio_poll_and_clear_framing_err()) {
            ++ferr_count;
        }
        if (spec.log_ctrl_edges) {
            const uint8_t cur_ctrl3 = (uint8_t)((gpio_get_all() >> P7501_PIN_NSW5V) & 0x07u);
            if (cur_ctrl3 != prev_ctrl3) {
                const uint32_t rel_ms = (uint32_t)((time_us_64() - t0_us) / 1000ULL);
                printf("\n[CTRL +%" PRIu32 "ms] NSW5V=%u TXD=%u XRESET=%u\n",
                       rel_ms,
                       (unsigned)(cur_ctrl3 & 1u),
                       (unsigned)((cur_ctrl3 >> 1u) & 1u),
                       (unsigned)((cur_ctrl3 >> 2u) & 1u));
                fflush(stdout);
                prev_ctrl3 = cur_ctrl3;
                ++ctrl_edges;
            }
        }

        if (!stdio_usb_connected()) {
            if (!counting_disconnect) {
                counting_disconnect = true;
                disconnect_deadline = make_timeout_time_ms(2000u);
            } else if (time_reached(disconnect_deadline)) {
                break;
            }
        } else {
            counting_disconnect = false;
        }

        bridge_drain_pio_rx(&usb_ring);
        const bool had_rx = bridge_flush_usb_ring(&usb_ring);

        const uint64_t poll_us = time_us_64();
        /* Flush pending single/double '~' after 250 ms if user wasn't typing '~~~'. */
        if ((tilde_run > 0u) && ((poll_us - tilde_first_us) >= 250000ULL)) {
            while (tilde_run > 0u) {
                bridge_filter_tx_byte(&usb_ring, (uint8_t)'~', &tx_count);
                --tilde_run;
            }
            last_tx_char_us = poll_us;
        }
        for (size_t burst = 0u; burst < 16u; ++burst) {
            bridge_drain_pio_rx(&usb_ring);
            if (picofw_hw_is_nsw5v_fault_latched() || !picofw_hw_is_nsw5v_high()) {
                dropout_abort = true;
                exit_requested = true;
                break;
            }
            const int ch = getchar_timeout_us(0u);
            if (ch == PICO_ERROR_TIMEOUT) {
                break;
            }
            const uint64_t now_us = time_us_64();
            if (ch == '~') {
                /* Hayes 50 ms pre-guard prevents binary streams containing '~~~' from exiting. */
                if ((tilde_run > 0u) || (last_tx_char_us == 0ULL) || ((now_us - last_tx_char_us) >= 50000ULL)) {
                    if (tilde_run == 0u) {
                        tilde_first_us = now_us;
                    }
                    ++tilde_run;
                    if (tilde_run >= 3u) {
                        exit_requested = true;
                        break;
                    }
                    continue;
                }
            }
            while (tilde_run > 0u) {
                bridge_filter_tx_byte(&usb_ring, (uint8_t)'~', &tx_count);
                --tilde_run;
            }
            last_tx_char_us = now_us;
            bridge_filter_tx_byte(&usb_ring, (uint8_t)ch, &tx_count);
        }
        if (!had_rx && !exit_requested) {
            bridge_drain_pio_rx(&usb_ring);
            if (!bridge_flush_usb_ring(&usb_ring)) {
                sleep_us(25u);
            }
        }
    }

    bool drain_truncated = false;
    if (exit_requested || dropout_abort) {
        /* Drain trailing USB CDC bytes across USB FS frame gaps: require a 10 ms quiet
         * guard window (capped at 100 ms / 16384 bytes) before returning to `PICO>` CLI. */
        const uint64_t drain_start_us = time_us_64();
        uint64_t last_rx_us = drain_start_us;
        bool reached_quiet = false;
        for (size_t drain = 0u; drain < 16384u; ++drain) {
            const int ch = getchar_timeout_us(200u);
            const uint64_t now_us = time_us_64();
            if (ch != PICO_ERROR_TIMEOUT) {
                last_rx_us = now_us;
            } else if ((uint64_t)(now_us - last_rx_us) >= 10000ULL) {
                reached_quiet = true;
                break;
            }
            if ((uint64_t)(now_us - drain_start_us) >= 100000ULL) {
                break;
            }
            picofw_wdt_kick();
        }
        if (!reached_quiet) {
            drain_truncated = true;
            for (size_t eol = 0u; eol < 512u; ++eol) {
                const int tail = getchar_timeout_us(500u);
                if ((tail == PICO_ERROR_TIMEOUT) || (tail == '\r') || (tail == '\n')) {
                    break;
                }
                picofw_wdt_kick();
            }
        }
    }

    bridge_drain_pio_rx(&usb_ring);
    (void)bridge_flush_usb_ring(&usb_ring);
    if (picofw_pio_poll_and_clear_framing_err()) {
        ++ferr_count;
    }
    const bool ovf = picofw_pio_had_rx_overflow();
    picofw_wdt_set_stage(PICOFW_WDT_STAGE_CLEANUP);
    (void)picofw_probe_dispatch_event(PICOFW_EV_BRIDGE_EXIT, false);
    (void)picofw_pio_set_baud(orig_baud);
    picofw_led_set_auto_mode(dropout_abort ? LED_MODE_BUS_FAULT : LED_MODE_HEARTBEAT_IDLE);
    if (dropout_abort) {
        picofw_cli_set_result("ERR", "EDROPOUT");
        printf("\nBRIDGE: ERROR (reason=NSW5V_DROPOUT rx=%" PRIu32 " tx=%" PRIu32 " ferr=%" PRIu32 " ctrl_edges=%" PRIu32 " overflow=%s drain_truncated=%s)\n",
               usb_ring.rx_count, tx_count, ferr_count, ctrl_edges,
               ovf ? "YES" : "NO", drain_truncated ? "YES" : "NO");
        return;
    }
    printf("\nBRIDGE: OK (rx=%" PRIu32 " tx=%" PRIu32 " ferr=%" PRIu32 " ctrl_edges=%" PRIu32 " overflow=%s drain_truncated=%s)\n",
           usb_ring.rx_count, tx_count, ferr_count, ctrl_edges,
           ovf ? "YES" : "NO", drain_truncated ? "YES" : "NO");
}
