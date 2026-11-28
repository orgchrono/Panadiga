/**
 * @file picofw_boottrace_cycle.c
 * @brief Pure C11 boot summary formatters and `BOOTFOLLOW` boot-cycle state machine.
 *
 * @standard ISO/IEC 9899:2011 (C11)
 */

#include "diag/picofw_boottrace_codec.h"

#include <inttypes.h>
#include <stdio.h>
#include <string.h>

static const char *verdict_name(picofw_boot_verdict_t v) {
    switch (v) {
        case PICOFW_BOOT_VERDICT_NO_UART:
            return "NO_UART";
        case PICOFW_BOOT_VERDICT_LOADER_ONLY:
            return "LOADER_ONLY";
        case PICOFW_BOOT_VERDICT_HDD_BRIDGE_WAIT_FAIL:
            return "HDD_BRIDGE_WAIT_FAIL";
        case PICOFW_BOOT_VERDICT_BGO_NFROM_FAULT:
            return "BGO_NFROM_FAULT";
        case PICOFW_BOOT_VERDICT_FPC_IC7501_MISMATCH:
            return "FPC_IC7501_MISMATCH";
        case PICOFW_BOOT_VERDICT_CLEAN_MAIN_OK:
            return "CLEAN_MAIN_OK";
        default:
            return "UNKNOWN";
    }
}

static const char *build_name(uint8_t build) {
    switch ((picofw_main_build_t)build) {
        case PICOFW_MAIN_BUILD_3060NP:
            return "3060NP";
        case PICOFW_MAIN_BUILD_3410PQ:
            return "3410PQ";
        default:
            return "UNKNOWN";
    }
}

size_t picofw_boot_classifier_format_summary(
    const picofw_boot_classifier_t *st,
    char *out,
    size_t cap
) {
    if ((st == NULL) || (out == NULL) || (cap == 0u)) {
        return 0u;
    }
    char op7f_csv[96];
    const uint32_t op7f_cnt = picofw_boot_classifier_format_op7f(st, op7f_csv, sizeof(op7f_csv));
    const picofw_boot_verdict_t verdict = picofw_boot_classifier_verdict(st);
    const int n = snprintf(
        out,
        cap,
        "@PICO_BOOT_CLASS verdict=%s build=%s hdd_autoboot=%u avout_ok=%u vmute0=%u "
        "ntsc=%u rsv_ok=%u hdd_fail=%u bgo_err=%u fpc_err=%u fpc_to=%u "
        "iic_err=%u odd_err=%u op7f_cnt=%u op7f=%s",
        verdict_name(verdict),
        build_name(st->main_build),
        st->hdd_autoboot_seen ? 1u : 0u,
        st->avout_init_ok ? 1u : 0u,
        st->avout_vmute_off ? 1u : 0u,
        st->tv_ntsc_seen ? 1u : 0u,
        st->sys_rsv_ok ? 1u : 0u,
        (unsigned)st->hdd_lba_fail_cnt,
        (unsigned)(st->nfrom_bgo_err_cnt + st->u99_cnt),
        (unsigned)st->fpc_err_cnt,
        (unsigned)st->fpc_to_cnt,
        (unsigned)st->iic_err_cnt,
        (unsigned)st->odd_80040904_cnt,
        (unsigned)op7f_cnt,
        op7f_csv
    );
    if (n < 0) {
        out[0] = '\0';
        return 0u;
    }
    return ((size_t)n < cap) ? (size_t)n : (cap - 1u);
}

size_t picofw_boot_classifier_format_deep(
    const picofw_boot_classifier_t *st,
    char *out,
    size_t cap
) {
    if ((st == NULL) || (out == NULL) || (cap == 0u)) {
        return 0u;
    }
    char reg_buf[8];
    char av_buf[12];
    char gui_buf[8];
    char wr_buf[6];
    char fmt_buf[14];
    char iic_buf[24];

    if (st->has_region) {
        (void)snprintf(reg_buf, sizeof(reg_buf), "0x%02X", (unsigned)st->region_code);
    } else {
        (void)snprintf(reg_buf, sizeof(reg_buf), "NONE");
    }
    if (st->has_avsel) {
        (void)snprintf(av_buf, sizeof(av_buf), "%u/%u",
                       (unsigned)st->avsel_video, (unsigned)st->avsel_audio);
    } else {
        (void)snprintf(av_buf, sizeof(av_buf), "NONE");
    }
    if (st->gui_mode >= 0) {
        (void)snprintf(gui_buf, sizeof(gui_buf), "%d", (int)st->gui_mode);
    } else {
        (void)snprintf(gui_buf, sizeof(gui_buf), "NONE");
    }
    if (st->hdd_writable >= 0) {
        (void)snprintf(wr_buf, sizeof(wr_buf), "%d", (int)st->hdd_writable);
    } else {
        (void)snprintf(wr_buf, sizeof(wr_buf), "NONE");
    }
    if (st->has_hdd_format) {
        (void)snprintf(fmt_buf, sizeof(fmt_buf), "0x%" PRIX32, st->hdd_format);
    } else {
        (void)snprintf(fmt_buf, sizeof(fmt_buf), "NONE");
    }
    if (st->has_avin_iic) {
        (void)snprintf(iic_buf, sizeof(iic_buf), "%u:0x%X@%" PRIu32,
                       (unsigned)st->avin_iic_target,
                       (unsigned)st->avin_iic_input,
                       st->avin_iic_line);
    } else {
        (void)snprintf(iic_buf, sizeof(iic_buf), "NONE");
    }

    const int n = snprintf(
        out,
        cap,
        "@PICO_DIAG_DEEP hw=%s market=%s timer=%s region=%s cav=%s "
        "avsel=%s gui=%s sys=%s hdd_wr=%s hdd_fmt=%s drv=%s avin_iic=%s",
        (st->hw_sys[0] != '\0') ? st->hw_sys : "UNKNOWN",
        (st->market[0] != '\0') ? st->market : "UNKNOWN",
        (st->timer_ver[0] != '\0') ? st->timer_ver : "NONE",
        reg_buf,
        (st->cav[0] != '\0') ? st->cav : "NONE",
        av_buf,
        gui_buf,
        (st->sys_state[0] != '\0') ? st->sys_state : "NONE",
        wr_buf,
        fmt_buf,
        (st->drive_rev[0] != '\0') ? st->drive_rev : "NONE",
        iic_buf
    );
    if (n < 0) {
        out[0] = '\0';
        return 0u;
    }
    return ((size_t)n < cap) ? (size_t)n : (cap - 1u);
}

/* ------------------------------------------------------------------------- *
 * Boot-cycle detector (`BOOTFOLLOW`)
 * ------------------------------------------------------------------------- */

void picofw_boot_cycle_init(picofw_boot_cycle_t *cy, uint32_t idle_report_ms, uint8_t ctrl3) {
    if (cy == NULL) {
        return;
    }
    memset(cy, 0, sizeof(*cy));
    cy->idle_report_us = idle_report_ms * 1000u;
    cy->prev_ctrl3 = ctrl3;
}

static void cycle_open(picofw_boot_cycle_t *cy, uint64_t start_us, uint8_t reason, uint32_t first_lines) {
    cy->had_previous = cy->active;
    if (cy->active) {
        cy->prev_cycle_no = cy->cycle_no;
        cy->prev_lines = cy->lines_in_cycle;
        cy->prev_start_us = cy->start_us;
    }
    cy->cycle_no += 1u;
    cy->active = true;
    cy->start_reason = reason;
    cy->end_reason = PICOFW_CYCLE_REASON_NONE;
    cy->start_us = start_us;
    cy->last_activity_us = start_us;
    cy->lines_in_cycle = first_lines;
    cy->report_pending = (first_lines > 0u);
}

void picofw_boot_cycle_attach(picofw_boot_cycle_t *cy, uint64_t now_us) {
    if (cy == NULL) {
        return;
    }
    cycle_open(cy, now_us, PICOFW_CYCLE_REASON_ATTACH, 0u);
}

/* A reset/wake edge opens a cycle unless the open one has not printed anything yet (debounce). */
static picofw_cycle_event_t cycle_try_edge_start(
    picofw_boot_cycle_t *cy,
    uint64_t now_us,
    uint8_t reason
) {
    if (cy->active && (cy->lines_in_cycle == 0u)) {
        return PICOFW_CYCLE_EV_NONE;
    }
    cycle_open(cy, now_us, reason, 0u);
    return PICOFW_CYCLE_EV_START;
}

picofw_cycle_event_t picofw_boot_cycle_on_ctrl(picofw_boot_cycle_t *cy, uint64_t now_us, uint8_t ctrl3) {
    if (cy == NULL) {
        return PICOFW_CYCLE_EV_NONE;
    }
    const uint8_t old = cy->prev_ctrl3;
    cy->prev_ctrl3 = ctrl3;
    const uint8_t fell = (uint8_t)(old & (uint8_t)~ctrl3);
    const uint8_t rose = (uint8_t)((uint8_t)~old & ctrl3);

    if ((fell & PICOFW_CTRL3_NSW5V) != 0u) {
        if (cy->active) {
            cy->active = false;
            cy->report_pending = false;
            cy->end_reason = PICOFW_CYCLE_REASON_STANDBY_FALL;
            return PICOFW_CYCLE_EV_END;
        }
        return PICOFW_CYCLE_EV_NONE;
    }
    if ((fell & PICOFW_CTRL3_XRESET) != 0u) {
        return cycle_try_edge_start(cy, now_us, PICOFW_CYCLE_REASON_XRESET_FALL);
    }
    if ((rose & PICOFW_CTRL3_NSW5V) != 0u) {
        return cycle_try_edge_start(cy, now_us, PICOFW_CYCLE_REASON_WAKE_RISE);
    }
    return PICOFW_CYCLE_EV_NONE;
}

picofw_cycle_event_t picofw_boot_cycle_on_line(
    picofw_boot_cycle_t *cy,
    uint64_t line_start_us,
    const char *line
) {
    if ((cy == NULL) || (line == NULL) || (line[0] == '\0')) {
        return PICOFW_CYCLE_EV_NONE;
    }
    const bool banner = (strstr(line, PICOFW_BOOT_BANNER_LINE) != NULL);

    if (!cy->active) {
        cycle_open(
            cy,
            line_start_us,
            banner ? PICOFW_CYCLE_REASON_BOOT_BANNER : PICOFW_CYCLE_REASON_ACTIVITY,
            1u
        );
        return PICOFW_CYCLE_EV_START;
    }
    if (banner && (cy->lines_in_cycle > 0u)) {
        cycle_open(cy, line_start_us, PICOFW_CYCLE_REASON_BOOT_BANNER, 1u);
        return PICOFW_CYCLE_EV_START;
    }
    cy->lines_in_cycle += 1u;
    cy->last_activity_us = line_start_us;
    cy->report_pending = true;
    return PICOFW_CYCLE_EV_NONE;
}

picofw_cycle_event_t picofw_boot_cycle_tick(picofw_boot_cycle_t *cy, uint64_t now_us) {
    if ((cy == NULL) || !cy->active || !cy->report_pending || (cy->idle_report_us == 0u)) {
        return PICOFW_CYCLE_EV_NONE;
    }
    if ((now_us >= cy->last_activity_us) && ((now_us - cy->last_activity_us) >= cy->idle_report_us)) {
        cy->report_pending = false;
        return PICOFW_CYCLE_EV_IDLE_REPORT;
    }
    return PICOFW_CYCLE_EV_NONE;
}

uint32_t picofw_boot_cycle_rel_us(const picofw_boot_cycle_t *cy, uint64_t abs_us) {
    if ((cy == NULL) || (abs_us < cy->start_us)) {
        return 0u;
    }
    const uint64_t d = abs_us - cy->start_us;
    return (d > 0xFFFFFFFFULL) ? 0xFFFFFFFFu : (uint32_t)d;
}

uint32_t picofw_boot_cycle_rel_ms(const picofw_boot_cycle_t *cy, uint64_t abs_us) {
    if ((cy == NULL) || (abs_us < cy->start_us)) {
        return 0u;
    }
    const uint64_t d = (abs_us - cy->start_us) / 1000ULL;
    return (d > 0xFFFFFFFFULL) ? 0xFFFFFFFFu : (uint32_t)d;
}

const char *picofw_boot_cycle_reason_name(uint8_t reason) {
    switch ((picofw_cycle_reason_t)reason) {
        case PICOFW_CYCLE_REASON_ATTACH:
            return "ATTACH";
        case PICOFW_CYCLE_REASON_XRESET_FALL:
            return "XRESET_FALL";
        case PICOFW_CYCLE_REASON_WAKE_RISE:
            return "WAKE_RISE";
        case PICOFW_CYCLE_REASON_BOOT_BANNER:
            return "BOOT_BANNER";
        case PICOFW_CYCLE_REASON_ACTIVITY:
            return "ACTIVITY";
        case PICOFW_CYCLE_REASON_STANDBY_FALL:
            return "STANDBY_FALL";
        case PICOFW_CYCLE_REASON_ABORT:
            return "ABORT";
        default:
            return "NONE";
    }
}
