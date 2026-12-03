/**
 * @file picofw_diag_watch.c
 * @brief Runtime PIO1 boot recovery watchdog (`DIAGWATCH`) with zero-overflow buffered RX.
 *
 * Decouples tight PIO1 FIFO draining (storing bytes/event timestamps in RAM first)
 * from USB CDC `printf()` calls so multi-line SD/BGO diagnostics never cause RX FIFO stalls.
 *
 * @standard ISO/IEC 9899:2011 (C11)
 */

#include "uart/picofw_diag_watch.h"
#include "cli/picofw_cli.h"
#include "common/picofw_cmd_arena.h"
#include "common/picofw_hex.h"
#include "uart/picofw_diag_watch_codec.h"
#include "uart/picofw_pio_loop.h"
#include "uart/picofw_uart_capture.h"
#include "uart/picofw_uart_pio_engine.h"
#include "flash/picofw_flash.h"
#include "hal/picofw_hw.h"
#include "hal/picofw_watchdog.h"
#include "hal/picofw_wireless_codec.h"
#include "pico/stdlib.h"

#include <inttypes.h>
#include <stdio.h>
#include <string.h>

typedef struct diagwatch_ctx {
    const picofw_diag_watch_spec_t *spec;
    picofw_diag_watch_state_t fsm;
    uint8_t *buf;
    size_t buf_cap;
    size_t total_len;
    size_t flushed_len;
    uint32_t pending_alerts;
    uint32_t rel_sw_ms;
    uint32_t rel_hit_flags;
    uint32_t sd_ok_ms;
    uint32_t fat_fail_ms;
    uint32_t load_fail_ms;
    uint32_t uncomp_fail_ms;
    uint32_t diag_exec_ms;
    uint32_t sd_err_ms;
    uint32_t odd_tray_ms;
    uint32_t cd_apc_ms;
    uint32_t bgo_fail_ms;
    uint32_t panamon_ms;
    uint32_t relock_ms;
    char injected_tx[36];
    size_t injected_len;
    bool tx_dispatched;
    bool relock_pending;
} diagwatch_ctx_t;

static void record_alert_timestamp(diagwatch_ctx_t *dc, uint32_t hit, uint32_t ms) {
    if ((hit & PICOFW_DIAG_EVT_SD_HW_OK) != 0u) dc->sd_ok_ms = ms;
    if ((hit & PICOFW_DIAG_EVT_FAT_FAIL) != 0u) dc->fat_fail_ms = ms;
    if ((hit & PICOFW_DIAG_EVT_SD_DIAG_LOAD_FAIL) != 0u) dc->load_fail_ms = ms;
    if ((hit & PICOFW_DIAG_EVT_SD_UNCOMPRESS_FAIL) != 0u) dc->uncomp_fail_ms = ms;
    if ((hit & PICOFW_DIAG_EVT_DIAG_EXEC) != 0u) dc->diag_exec_ms = ms;
    if ((hit & PICOFW_DIAG_EVT_SD_ERR) != 0u) dc->sd_err_ms = ms;
    if ((hit & PICOFW_DIAG_EVT_ODD_TRAY_FAIL) != 0u) dc->odd_tray_ms = ms;
    if ((hit & PICOFW_DIAG_EVT_CD_APC_ERR) != 0u) dc->cd_apc_ms = ms;
    if ((hit & PICOFW_DIAG_EVT_BGO_FAIL) != 0u) dc->bgo_fail_ms = ms;
    dc->pending_alerts |= hit;
}

static void diagwatch_on_byte(void *raw_ctx, uint8_t b, uint32_t rel_us, bool *out_stop) {
    (void)out_stop;
    diagwatch_ctx_t *dc = (diagwatch_ctx_t *)raw_ctx;
    const uint32_t ms = rel_us / 1000u;

    if (dc->total_len < dc->buf_cap) {
        dc->buf[dc->total_len++] = b;
    }

    char tx_ch = '\0';
    bool release_now = false;
    bool relock_now = false;
    const uint32_t hit = picofw_diag_watch_feed_byte_ex(
        &dc->fsm, dc->spec, b, &tx_ch, &release_now, &relock_now
    );
    if (relock_now) {
        picofw_flash_set_upper_nor_unlocked(false);
    }
    if (release_now) {
        picofw_pio_release_sw_uart_now();
        dc->rel_sw_ms = ms;
        dc->rel_hit_flags = hit;
        dc->pending_alerts |= PICOFW_DIAG_EVT_SERIAL_BOOT;
    }
    record_alert_timestamp(dc, hit, ms);

    if (tx_ch != '\0') {
        size_t tx_len = 0u;
        if (tx_ch == 'U') {
            tx_len = sizeof(PICOFW_DIAG_WATCH_UNLOCK_TX) - 1u;
            memcpy(dc->injected_tx, PICOFW_DIAG_WATCH_UNLOCK_TX, tx_len + 1u);
            picofw_pio_tx_bytes((const uint8_t *)dc->injected_tx, tx_len, false);
            dc->injected_len = tx_len;
            dc->panamon_ms = ms;
            dc->tx_dispatched = true;
        } else if (tx_ch == 'L') {
            tx_len = sizeof(PICOFW_DIAG_WATCH_LOCK_TX) - 1u;
            picofw_pio_tx_bytes((const uint8_t *)PICOFW_DIAG_WATCH_LOCK_TX, tx_len, false);
            picofw_flash_set_upper_nor_unlocked(false);
            dc->relock_ms = ms;
            dc->relock_pending = true;
        } else if (tx_ch == 'T') {
            const uint8_t idx = (dc->fsm.txn_cursor > 0u) ? (uint8_t)(dc->fsm.txn_cursor - 1u) : 0u;
            const char *step = (idx < dc->spec->txn_count) ? dc->spec->txn_steps[idx] : "";
            tx_len = strlen(step);
            if (tx_len > 0u && tx_len < sizeof(dc->injected_tx)) {
                memcpy(dc->injected_tx, step, tx_len + 1u);
                picofw_pio_tx_bytes((const uint8_t *)dc->injected_tx, tx_len, false);
                const char s0 = (char)(step[0] & ~0x20);
                if (s0 == 'W' || s0 == 'E' || s0 == 'F' || s0 == 'J') {
                    picofw_wireless_consume_nor_op(picofw_wireless_global_state());
                }
                dc->injected_len = tx_len;
                dc->panamon_ms = ms;
                dc->tx_dispatched = true;
            }
        } else {
            tx_len = picofw_diag_watch_format_tx(dc->spec, dc->injected_tx, sizeof(dc->injected_tx));
            if (tx_len <= 1u) {
                const uint8_t tx_u8 = (uint8_t)tx_ch;
                picofw_pio_tx_bytes(&tx_u8, 1u, false);
                dc->injected_tx[0] = tx_ch;
                tx_len = 1u;
            } else {
                picofw_pio_tx_bytes((const uint8_t *)dc->injected_tx, tx_len, false);
            }
            const char u_ch = (char)(tx_ch & ~0x20);
            if (u_ch == 'W' || u_ch == 'E' || u_ch == 'F' || u_ch == 'J') {
                picofw_wireless_consume_nor_op(picofw_wireless_global_state());
            }
            dc->injected_len = tx_len;
            dc->panamon_ms = ms;
            dc->tx_dispatched = true;
        }
    }
}

static void flush_pending_rx_bytes(diagwatch_ctx_t *dc) {
    while (dc->flushed_len < dc->total_len) {
        picofw_print_ascii_byte(dc->buf[dc->flushed_len++], '[', ']');
    }
}

static void flush_pending_alerts(diagwatch_ctx_t *dc) {
    const uint32_t flags = dc->pending_alerts;
    if (flags == 0u && !dc->tx_dispatched && !dc->relock_pending) {
        return;
    }
    dc->pending_alerts = 0u;
    if (dc->rel_hit_flags != 0u) {
        const uint32_t rhit = dc->rel_hit_flags;
        dc->rel_hit_flags = 0u;
        printf("\n[DIAGWATCH +%" PRIu32 "ms] %s -> SW_UART released Hi-Z (Q7514 TX ready)\n",
               dc->rel_sw_ms,
               ((rhit & PICOFW_DIAG_EVT_SERIAL_BOOT) != 0u) ? "serial boot mode" : "DDR CHECK: OK");
    }
    if ((flags & PICOFW_DIAG_EVT_SD_HW_OK) != 0u)
        printf("\n[DIAGWATCH +%" PRIu32 "ms] STAGE: SD hardware 4-bit init OK (... SD init end)\n", dc->sd_ok_ms);
    if ((flags & PICOFW_DIAG_EVT_FAT_FAIL) != 0u)
        printf("\n[DIAGWATCH +%" PRIu32 "ms] ALERT: FAT16 Mount/Open error emitted by bootloader (-10010/-10020/-10025)\n", dc->fat_fail_ms);
    if ((flags & PICOFW_DIAG_EVT_SD_DIAG_LOAD_FAIL) != 0u)
        printf("\n[DIAGWATCH +%" PRIu32 "ms] ALERT: SD diag load failed[0] (if no FAT Mount/Open error: fat_read 0x20000 failed / <128KiB)\n", dc->load_fail_ms);
    if ((flags & PICOFW_DIAG_EVT_SD_UNCOMPRESS_FAIL) != 0u)
        printf("\n[DIAGWATCH +%" PRIu32 "ms] ALERT: DIGADIAG uncompress/header error detected\n", dc->uncomp_fail_ms);
    if ((flags & PICOFW_DIAG_EVT_DIAG_EXEC) != 0u)
        printf("\n[DIAGWATCH +%" PRIu32 "ms] STAGE: DIGADIAG.FRM decompressed & jumped\n", dc->diag_exec_ms);
    if ((flags & PICOFW_DIAG_EVT_SD_ERR) != 0u)
        printf("\n[DIAGWATCH +%" PRIu32 "ms] ALERT: SDDIAG 4-bit status failure detected (-91006/-90002/-90001)\n", dc->sd_err_ms);
    if ((flags & PICOFW_DIAG_EVT_ODD_TRAY_FAIL) != 0u)
        printf("\n[DIAGWATCH +%" PRIu32 "ms] ALERT: ODD tray close error detected (** can not close tray ** / 80045300)\n", dc->odd_tray_ms);
    if ((flags & PICOFW_DIAG_EVT_CD_APC_ERR) != 0u)
        printf("\n[DIAGWATCH +%" PRIu32 "ms] ALERT: CDDIAG laser APC error detected (80040904 / 0x83A7)\n", dc->cd_apc_ms);
    if ((flags & PICOFW_DIAG_EVT_BGO_FAIL) != 0u)
        printf("\n[DIAGWATCH +%" PRIu32 "ms] ALERT: BGO driver init failure detected\n", dc->bgo_fail_ms);
    if (dc->tx_dispatched) {
        dc->tx_dispatched = false;
        if (dc->injected_len <= 1u) {
            printf("\n[DIAGWATCH +%" PRIu32 "ms] PANAMON1> matched -> injected '%c'\n",
                   dc->panamon_ms, dc->injected_tx[0]);
        } else {
            printf("\n[DIAGWATCH +%" PRIu32 "ms] PANAMON1> matched -> injected %.*s\n",
                   dc->panamon_ms, (int)(dc->injected_len - 1u), dc->injected_tx);
        }
    }
    if (dc->relock_pending) {
        dc->relock_pending = false;
        printf("\n[DIAGWATCH +%" PRIu32 "ms] PANAMON1> auto-relock -> emitted U LOCK\r\n",
               dc->relock_ms);
    }
    stdio_flush();
}

static void diagwatch_on_tick(void *raw_ctx, uint32_t rel_us, bool *out_stop) {
    (void)rel_us;
    (void)out_stop;
    diagwatch_ctx_t *dc = (diagwatch_ctx_t *)raw_ctx;
    flush_pending_rx_bytes(dc);
    flush_pending_alerts(dc);
}

static picofw_diag_watch_spec_t s_dw_spec;
static diagwatch_ctx_t s_dw_ctx;

void picofw_cmd_diag_watch(const char *arg) {
    picofw_diag_watch_spec_t *const spec = &s_dw_spec;
    if (!picofw_diag_watch_parse_args(arg, spec)) {
        picofw_cli_set_result("ERR", "EINVAL");
        printf("DIAGWATCH: ERROR (Usage: DIAGWATCH [ms] [NORMAL|JIG[:ms]|PREJIG[:ms]|NOPULL] [AUTO|BYPASS|READ[:a[,n]]|WRITE:<a,v>|FORMAT|DUMP|JUMP:<a>|ERASE:<a_nvram>|QUIT|NONE] [RELEASE|HOLD] [WAKE[:ms]])\n");
        return;
    }
    picofw_diag_watch_apply_policy(spec);

    picofw_hw_enforce_nsw5v_hiz();
    if (picofw_pio_get_baud() != PICOFW_UART_DEFAULT_BAUD) {
        (void)picofw_pio_set_baud(PICOFW_UART_DEFAULT_BAUD);
    }
    if (picofw_pio_get_framing() != PICOFW_FRAMING_8N1) {
        (void)picofw_pio_set_framing(PICOFW_FRAMING_8N1);
    }

    if (spec->wait_for_wake) {
        uint32_t wake_mv = 0u;
        uint32_t wake_ms = 0u;
        char v_buf[8];
        const bool prestrap = spec->no_xreset && (spec->boot_action == PICOFW_BOOT_ACTION_JIG);
        if (!picofw_pio_wait_standby_wake("DIAGWATCH", spec->wake_timeout_ms, prestrap, &wake_mv, &wake_ms)) {
            if (spec->nor_unlock) {
                picofw_flash_set_upper_nor_unlocked(false);
            }
            printf("DIAGWATCH: OK (rx=0 bytes, ferr=0, events=0x0000, sw_rel=NO, tx=NO, ovf=NO, aborted=YES)\n");
            printf("[DIAGWATCH] Notice: Standby wake not observed within %" PRIu32 " ms (VDD=%sV)\n",
                   wake_ms, picofw_fmt_mv_volts(wake_mv, v_buf));
            return;
        }
        printf("[DIAGWATCH +%" PRIu32 "ms] WAKE edge detected (VDD=%sV) -> starting capture\n",
               wake_ms, picofw_fmt_mv_volts(wake_mv, v_buf));
    }

    if (!picofw_cli_arena_enter(PICOFW_ARENA_OWNER_DIAG, "DIAGWATCH")) {
        if (spec->nor_unlock) {
            picofw_flash_set_upper_nor_unlocked(false);
        }
        return;
    }

    size_t buf_cap = 0u;
    memset(&s_dw_ctx, 0, sizeof(s_dw_ctx));
    s_dw_ctx.spec = spec;
    s_dw_ctx.buf = picofw_uart_rx_buffer(&buf_cap);
    s_dw_ctx.buf_cap = buf_cap;
    picofw_diag_watch_init(&s_dw_ctx.fsm);

    printf("=== DIAGWATCH PIO1 (baud=%" PRIu32 " framing=%s ms=%" PRIu32 " boot=%d hold=%" PRIu32 " act=%d rel_ddr=%s no_xrst=%s) ===\n",
           picofw_pio_get_baud(),
           picofw_framing_name(picofw_pio_get_framing()),
           spec->timeout_ms,
           (int)spec->boot_action,
           spec->jig_hold_ms,
           (int)spec->action,
           spec->release_on_ddr ? "YES" : "NO",
           spec->no_xreset ? "YES" : "NO");
    fflush(stdout);

    const picofw_pio_loop_cfg_t cfg = {
        .window_ms = spec->timeout_ms,
        .boot_action = spec->boot_action,
        .jig_hold_ms = spec->jig_hold_ms,
        .manage_session = true,
        .no_xreset = spec->no_xreset,
        .auto_release_serial_boot = false,
        .allow_cdc_abort = true,
        .on_rx_byte = diagwatch_on_byte,
        .on_tick = diagwatch_on_tick,
        .on_sw_rel = NULL,
        .ctx = &s_dw_ctx,
    };
    picofw_pio_loop_metrics_t m;
    picofw_pio_run_session(&cfg, &m);
    if (spec->nor_unlock || spec->action == PICOFW_DIAG_ACT_WRITE ||
        spec->action == PICOFW_DIAG_ACT_ERASE || spec->action == PICOFW_DIAG_ACT_FORMAT ||
        spec->action == PICOFW_DIAG_ACT_TXN) {
        picofw_flash_set_upper_nor_unlocked(false);
    }
    flush_pending_rx_bytes(&s_dw_ctx);
    flush_pending_alerts(&s_dw_ctx);
    picofw_arena_release(PICOFW_ARENA_OWNER_DIAG);
    stdio_flush();

    if (m.rx_bytes == 0u) {
        const uint32_t end_mv = picofw_hw_read_vdd_mv();
        if (end_mv < PICOFW_SSOT_VDD_MIN_MV) {
            char v_buf[8];
            printf("\n[DIAGWATCH] Notice: Target P7501 rails OFF / Standby (VDD=%sV) — wake unit or use WAKE:30000\n",
                   picofw_fmt_mv_volts(end_mv, v_buf));
        }
    }

    printf("\nDIAGWATCH: OK (rx=%" PRIu32 " bytes, ferr=%" PRIu32 ", events=0x%04" PRIX32 ", sw_rel=%s, tx=%s, relock=%s, ovf=%s, aborted=%s)\n",
           m.rx_bytes,
           m.framing_errors,
           s_dw_ctx.fsm.seen_events,
           s_dw_ctx.fsm.sw_uart_released ? "YES" : "NO",
           s_dw_ctx.fsm.tx_dispatched ? "YES" : "NO",
           s_dw_ctx.fsm.relock_dispatched ? "YES" : "NO",
           m.overflow ? "YES" : "NO",
           m.aborted ? "YES" : "NO");
    printf("[DIAGWATCH] Diagnosis: %s\n", picofw_diag_watch_diagnosis(s_dw_ctx.fsm.seen_events));
}
