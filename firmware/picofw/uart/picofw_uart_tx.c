/**
 * @file picofw_uart_tx.c
 * @brief Active PIO1 TX (`UARTTXHEX`) and pattern-triggered inject (`WAITTX`).
 *
 * @standard ISO/IEC 9899:2011 (C11)
 */

#include "uart/picofw_uart_tx.h"

#include "cli/picofw_cli.h"
#include "cli/picofw_cli_sys.h"
#include "common/picofw_hex.h"
#include "flash/picofw_bus_policy.h"
#include "hal/picofw_hw.h"
#include "hal/picofw_led.h"
#include "hal/picofw_watchdog.h"
#include "picofw_types.h"
#include "uart/picofw_pio_loop.h"
#include "uart/picofw_uart_codec.h"
#include "uart/picofw_uart_pio_engine.h"

#include "pico/stdlib.h"

#include <inttypes.h>
#include <stdio.h>
#include <string.h>

typedef struct tx_stream_ctx {
    const char *trigger;
    uint8_t ring[PICOFW_WAITTX_MAX_TRIGGER + 1u];
    size_t ring_len;
    bool triggered;
} tx_stream_ctx_t;

static void tx_print_on_byte(void *raw_ctx, uint8_t byte, uint32_t rel_us, bool *out_stop) {
    (void)rel_us;
    tx_stream_ctx_t *ctx = (tx_stream_ctx_t *)raw_ctx;
    picofw_print_ascii_byte(byte, '[', ']');
    if (ctx != NULL && ctx->trigger != NULL && !ctx->triggered &&
        picofw_rolling_match_push(ctx->ring, &ctx->ring_len, sizeof(ctx->ring), byte, ctx->trigger)) {
        ctx->triggered = true;
        if (out_stop != NULL) {
            *out_stop = true;
        }
    }
}

static void waittx_on_sw_rel(void *raw_ctx, uint32_t rel_us, const char *reason) {
    (void)raw_ctx;
    (void)rel_us;
    printf("\n[SW_UART] %s -> Hi-Z -> Q7514 active\n", reason);
    fflush(stdout);
}

static void run_tx_print_loop(
    uint32_t window_ms,
    picofw_boot_action_t boot_action,
    uint32_t jig_hold_ms,
    bool auto_rel,
    picofw_pio_loop_sw_rel_fn on_sw_rel,
    tx_stream_ctx_t *ctx,
    picofw_pio_loop_metrics_t *out_m
) {
    const picofw_pio_loop_cfg_t cfg = {
        .window_ms = window_ms,
        .boot_action = boot_action,
        .jig_hold_ms = jig_hold_ms,
        .manage_session = false,
        .auto_release_serial_boot = auto_rel,
        .allow_cdc_abort = true,
        .on_rx_byte = tx_print_on_byte,
        .on_tick = NULL,
        .on_sw_rel = on_sw_rel,
        .ctx = ctx,
    };
    picofw_pio_run_session(&cfg, out_m);
}

void picofw_cmd_uart_tx_hex(const char *arg) {
    if (!picofw_hw_is_nsw5v_high() || picofw_hw_is_nsw5v_fault_latched()) {
        picofw_cli_set_result("ERR", "EOFFLINE");
        printf("[UARTTXHEX] ERROR EOFFLINE: Target NSW5V LOW or fault latched.\n");
        return;
    }
    static char s_tok1[(PICOFW_UART_HEX_MAX_BYTES * 2u) + 12u];
    static uint8_t s_tx_buf[PICOFW_UART_HEX_MAX_BYTES];
    char tok2[24] = {0};
    s_tok1[0] = '\0';
    const char *cur = picofw_next_token(arg, s_tok1, sizeof(s_tok1));
    if (cur == NULL || s_tok1[0] == '\0') {
        picofw_cli_set_result("ERR", "EINVAL");
        printf("[UARTTXHEX] ERROR: Usage UARTTXHEX [LOW:]<hex|BRK> [rx_ms]\n");
        return;
    }

    bool force_low = false;
    const char *payload_tok = s_tok1;
    if (picofw_ascii_iprefix(s_tok1, "LOW:")) {
        force_low = true;
        payload_tok = s_tok1 + 4;
    }

    uint32_t wait_ms = 1500u;
    if (picofw_next_token(cur, tok2, sizeof(tok2)) != NULL) {
        wait_ms = picofw_parse_uint32_clamped(tok2, 1500u, 100u, 20000u);
    }

    size_t tx_len = 0u;
    const bool is_break = picofw_ascii_ieq(payload_tok, "BRK") || picofw_ascii_ieq(payload_tok, "BREAK");
    if (!is_break && !picofw_decode_hex_bytes(payload_tok, s_tx_buf, sizeof(s_tx_buf), &tx_len)) {
        picofw_cli_set_result("ERR", "EINVAL");
        printf("[UARTTXHEX] ERROR: Invalid hex payload '%s'.\n", payload_tok);
        return;
    }
    picofw_bus_deny_t deny = PICOFW_BUS_ALLOW;
    if (!is_break && !picofw_bus_check_uart_tx_payload(s_tx_buf, tx_len, false, &deny)) {
        picofw_cli_set_result("ERR", "E05");
        printf("[UARTTXHEX] BLOCKED (%s)\n", picofw_bus_deny_name(deny));
        return;
    }

    picofw_wdt_set_stage(PICOFW_WDT_STAGE_TX_WAIT);
    picofw_led_set_auto_mode(LED_MODE_BUS_ACTIVE);
    picofw_pio_begin_rx_session(PICOFW_BOOT_ACTION_PASSIVE);
    if (is_break) {
        picofw_pio_tx_break_ms(120u, force_low);
    } else {
        picofw_pio_tx_bytes(s_tx_buf, tx_len, force_low);
    }

    tx_stream_ctx_t ctx = { .trigger = NULL, .ring_len = 0u, .triggered = false };
    picofw_pio_loop_metrics_t m;
    run_tx_print_loop(
        wait_ms, PICOFW_BOOT_ACTION_PASSIVE, 0u, false, NULL, &ctx, &m
    );

    picofw_wdt_set_stage(PICOFW_WDT_STAGE_CLEANUP);
    picofw_pio_end_session();
    picofw_led_set_auto_mode(LED_MODE_HEARTBEAT_IDLE);
    if (m.rx_bytes > 0u) {
        putchar('\n');
    }
    printf("UARTTXHEX: OK (tx=%s, sw_uart=%s, rx=%" PRIu32 " bytes)\n",
           is_break ? "BREAK_120MS" : "HEX", force_low ? "LOW" : "HIZ_Q7514_ON", m.rx_bytes);
}

void picofw_cmd_waittx(const char *arg) {
    if (!picofw_hw_is_nsw5v_high() || picofw_hw_is_nsw5v_fault_latched()) {
        picofw_cli_set_result("ERR", "EOFFLINE");
        printf("[WAITTX] ERROR EOFFLINE: Target NSW5V LOW or fault latched.\n");
        return;
    }
    picofw_waittx_spec_t spec;
    if (!picofw_parse_waittx_args(arg, &spec)) {
        picofw_cli_set_result("ERR", "EINVAL");
        printf("[WAITTX] ERROR: Usage WAITTX <timeout_ms> <NORMAL|JIG|JIG:ms|NOPULL> \"<trigger>\" <hex|BRK> [post_ms]\n");
        return;
    }
    picofw_bus_deny_t deny = PICOFW_BUS_ALLOW;
    if (!spec.tx_break && !picofw_bus_check_uart_tx_payload(spec.tx_bytes, spec.tx_len, false, &deny)) {
        picofw_cli_set_result("ERR", "E05");
        printf("[WAITTX] BLOCKED (%s)\n", picofw_bus_deny_name(deny));
        return;
    }

    printf("=== WAITTX: baud=%" PRIu32 " timeout=%" PRIu32 "ms hold=%" PRIu32 "ms trigger=\"%s\" post=%" PRIu32 "ms ===\n",
           picofw_pio_get_baud(), spec.timeout_ms, spec.jig_hold_ms, spec.trigger, spec.post_rx_ms);
    fflush(stdout);

    picofw_wdt_set_stage(PICOFW_WDT_STAGE_RESET_SYNC);
    picofw_led_set_auto_mode(LED_MODE_BUS_ACTIVE);
    picofw_pio_begin_rx_session_ex(spec.boot_action, spec.jig_hold_ms);

    tx_stream_ctx_t ctx = { .trigger = spec.trigger, .ring_len = 0u, .triggered = false };
    picofw_pio_loop_metrics_t m1;
    run_tx_print_loop(
        spec.timeout_ms,
        spec.boot_action,
        spec.jig_hold_ms,
        spec.boot_action == PICOFW_BOOT_ACTION_JIG,
        waittx_on_sw_rel,
        &ctx,
        &m1
    );

    uint32_t total_rx = m1.rx_bytes;
    if (ctx.triggered && !m1.aborted) {
        picofw_wdt_set_stage(PICOFW_WDT_STAGE_TX_WAIT);
        printf("\n[WAITTX] Trigger matched! Injecting payload via Q7514 (SW_UART=Hi-Z)...\n");
        fflush(stdout);
        if (spec.tx_break) {
            picofw_pio_tx_break_ms(120u, false);
        } else {
            picofw_pio_tx_bytes(spec.tx_bytes, spec.tx_len, false);
        }

        ctx.trigger = NULL;
        picofw_pio_loop_metrics_t m2;
        run_tx_print_loop(
            spec.post_rx_ms, PICOFW_BOOT_ACTION_PASSIVE, 0u, false, NULL, &ctx, &m2
        );
        total_rx += m2.rx_bytes;
    }

    picofw_wdt_set_stage(PICOFW_WDT_STAGE_CLEANUP);
    picofw_pio_end_session();
    picofw_led_set_auto_mode(LED_MODE_HEARTBEAT_IDLE);
    printf("\nWAITTX: OK (triggered=%s, rx=%" PRIu32 " bytes)\n",
           ctx.triggered ? "YES" : "NO", total_rx);
}
