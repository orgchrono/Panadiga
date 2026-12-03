/**
 * @file picofw_fmu_batch.c
 * @brief Batch single-byte FMU response sweep (`FMUBATCH`) over P7501 SC0.
 *
 * @standard ISO/IEC 9899:2011 (C11)
 */

#include "uart/picofw_fmu_probe.h"
#include "uart/picofw_fmu_internal.h"
#include "uart/picofw_uart_capture.h"
#include "uart/picofw_uart_pio_engine.h"
#include "cli/picofw_cli.h"
#include "common/picofw_cmd_arena.h"
#include "hal/picofw_led.h"
#include "hal/picofw_watchdog.h"
#include "picofw_types.h"

#include <inttypes.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include "pico/stdlib.h"
#include "pico/time.h"

void picofw_cmd_fmu_batch(const char *arg) {
    uint32_t start_b = 0U;
    uint32_t count_b = 16U;
    uint32_t offset_ms = 20U;
    picofw_fmu_parse_batch_args(arg, &start_b, &count_b, &offset_ms);

    printf("\n=== FMUBATCH (0x%02" PRIX32 "..0x%02" PRIX32 ", offset=%" PRIu32 " ms after wait 1 second) ===\n",
           start_b, start_b + count_b - 1U, offset_ms);

    if (!picofw_cli_arena_enter(PICOFW_ARENA_OWNER_DIAG, "FMUBATCH")) {
        return;
    }

    size_t rx_cap = 0U;
    uint8_t *rx_buf = picofw_uart_rx_buffer(&rx_cap);
    const uint32_t buf_lim = (rx_cap < 512U) ? (uint32_t)rx_cap : 512U;
    bool aborted = false;

    for (uint32_t b = start_b; !aborted && (b < (start_b + count_b)); b++) {
        const uint8_t bval = (uint8_t)b;
        picofw_fmu_phase_state_t st;
        picofw_fmu_start_phase_session(&st);
        picofw_wdt_set_stage(PICOFW_WDT_STAGE_PROBE_SWEEP);

        uint32_t rx_len = 0U;
        bool sent = false;
        uint8_t post_byte = 0U;
        bool got_post = false;
        uint32_t post_dt = 0U;
        uint32_t tx_us = 0U;
        uint32_t target_tx_us = 0U;
        const uint64_t t0_us = time_us_64();
        const uint64_t deadline_us = t0_us + ((uint64_t)PICOFW_FMU_BATCH_WINDOW_MS * 1000ULL);

        while (!got_post && !aborted && picofw_wdt_loop_step(t0_us, deadline_us, true, &aborted)) {
            const uint32_t now_us = time_us_32();
            while (picofw_fmu_pop_rx_byte(rx_buf, &rx_len, buf_lim)) {
                const uint8_t rx_b = rx_buf[rx_len - 1U];
                if (!sent) {
                    bool rel_sw = false;
                    bool saw_serial = false;
                    bool saw_wait1 = false;
                    picofw_fmu_feed_byte(&st, 0U, rx_b, now_us, &rel_sw, &saw_serial, &saw_wait1);
                    if ((offset_ms == 8888U) && saw_serial) {
                        picofw_pio_tx_bytes(&bval, 1u, false);
                        sent = true;
                        tx_us = time_us_32();
                    } else if (saw_wait1) {
                        target_tx_us = now_us + (offset_ms * 1000UL);
                    }
                } else {
                    post_byte = rx_b;
                    post_dt = time_us_32() - tx_us;
                    got_post = true;
                    break;
                }
            }

            if (!aborted && st.wait1_seen && (!sent) && (offset_ms != 8888U) &&
                ((uint32_t)(now_us - target_tx_us) < 0x80000000UL)) {
                picofw_pio_tx_bytes(&bval, 1u, false);
                sent = true;
                tx_us = time_us_32();
            }
        }

        const char printable = ((post_byte >= 0x20U) && (post_byte <= 0x7EU)) ? (char)post_byte : '.';
        printf("  0x%02X: trig=%d delay=%" PRIu32 " us first=0x%02X ('%c')\n",
               bval, sent ? 1 : 0, post_dt, post_byte, printable);
        if (got_post && ((post_dt < 980000UL) || (post_dt == 0U))) {
            printf("  [!!! HIT ON BYTE 0x%02X !!!]\n", bval);
            break;
        }
    }

    picofw_wdt_set_stage(PICOFW_WDT_STAGE_CLEANUP);
    picofw_pio_end_session();
    picofw_arena_release(PICOFW_ARENA_OWNER_DIAG);
    picofw_led_set_auto_mode(LED_MODE_HEARTBEAT_IDLE);
    if (aborted) {
        picofw_cli_set_result("ERR", "EABORT");
    }
    printf("FMUBATCH: OK%s\n", aborted ? " (aborted=YES)" : "");
}
