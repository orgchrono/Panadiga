/**
 * @file digaos_adapt_cmds.c
 * @brief Imperative Shell Handlers for Multi-Model DIGA Catalog & Safe Hardware Adaptation.
 *
 * HARDWARE-INTEROPERABILITY PROTOTYPE -- NOT LEGALLY CLEAN-ROOM.
 *
 * @standard ISO/IEC 9899:2011 (C11)
 */

#include "kernel/digaos_adapt_cmds.h"

#include "drivers/digaos_drivers.h"

#include <string.h>

static void adapt_put_u32_dec(uint32_t value) {
    char buf[12];
    size_t len = 0u;
    if (value == 0UL) {
        (void)digaos_uart0_putc('0');
        return;
    }
    while ((value > 0UL) && (len < sizeof(buf))) {
        buf[len++] = (char)('0' + (char)(value % 10UL));
        value /= 10UL;
    }
    while (len > 0u) {
        --len;
        (void)digaos_uart0_putc(buf[len]);
    }
}

static void adapt_put_hex_u32(uint32_t value) {
    static const char k_hex[] = "0123456789ABCDEF";
    digaos_uart0_puts("0x");
    for (int shift = 28; shift >= 0; shift -= 4) {
        (void)digaos_uart0_putc(k_hex[(value >> (uint32_t)shift) & 0x0FUL]);
    }
}

static char adapt_upper(char ch) {
    if ((ch >= 'a') && (ch <= 'z')) {
        return (char)(ch - ('a' - 'A'));
    }
    return ch;
}

static bool adapt_contains_ci(const char *haystack, const char *needle) {
    if ((haystack == NULL) || (needle == NULL) || (*needle == '\0')) {
        return true;
    }
    for (const char *h = haystack; *h != '\0'; ++h) {
        const char *p = h;
        const char *q = needle;
        while ((*p != '\0') && (*q != '\0') && (adapt_upper(*p) == adapt_upper(*q))) {
            ++p;
            ++q;
        }
        if (*q == '\0') {
            return true;
        }
    }
    return false;
}

static const char *video_strat_name(digaos_video_encoder_strategy_t strat) {
    switch (strat) {
    case DIGAOS_VIDEO_STRAT_BH7629_BR_NA:
        return "BH7629_BR_NA";
    case DIGAOS_VIDEO_STRAT_C1AB2379_EC:
        return "C1AB2379_EC";
    case DIGAOS_VIDEO_STRAT_DIRECT_DAC:
        return "DIRECT_DAC";
    default:
        return "UNKNOWN";
    }
}

static void print_plan_details(const char *tag, const digaos_hw_plan_t *p) {
    digaos_uart0_puts(tag);
    digaos_uart0_puts(" model=");
    digaos_uart0_puts((p->model != NULL) ? p->model->model_id : "UNADAPTED");
    digaos_uart0_puts(" series=");
    digaos_uart0_puts((p->model != NULL) ? p->model->series : "none");
    digaos_uart0_puts(" soc_core=");
    digaos_uart0_puts((*p->soc_core_id != '\0') ? p->soc_core_id : "unknown");
    digaos_uart0_puts(" board=");
    digaos_uart0_puts((p->board != NULL) ? p->board->id : "none");
    digaos_uart0_puts(" pcb=");
    digaos_uart0_puts(((p->board != NULL) && (*p->board->pcb_code != '\0')) ? p->board->pcb_code : "n/a");
    digaos_uart0_puts(" train=");
    digaos_uart0_puts((p->train != NULL) ? p->train->id : "none");
    digaos_uart0_puts(" am34_mmio=");
    digaos_uart0_puts(p->allow_am34_mmio ? "ON" : "ISOLATED");
    digaos_uart0_puts(" ipl_ro_end=");
    adapt_put_hex_u32(p->ipl_ro_end_off);
    digaos_uart0_puts(" bgo=");
    if (p->bgo.supported) {
        adapt_put_hex_u32(p->bgo.bgo_uncached_base_va);
        digaos_uart0_puts("x");
        adapt_put_u32_dec((uint32_t)p->bgo.sector_count);
    } else {
        digaos_uart0_puts("OFF");
    }
    digaos_uart0_puts(" video=");
    digaos_uart0_puts(video_strat_name(p->video_strategy));
    digaos_uart0_puts(" reason=");
    digaos_uart0_puts(p->adaptation_reason);
    digaos_uart0_puts("\r\n");
}

bool digaos_cmd_models(const char *arg) {
    while ((arg != NULL) && (*arg == ' ')) {
        ++arg;
    }
    const bool has_filter = (arg != NULL) && (*arg != '\0');
    uint16_t matches = 0u;

    digaos_uart0_puts("[MODELS] ssot_total=");
    adapt_put_u32_dec(DIGAOS_SSOT_MODEL_COUNT);
    digaos_uart0_puts(" boards=");
    adapt_put_u32_dec(DIGAOS_SSOT_BOARD_COUNT);
    digaos_uart0_puts(" socs=");
    adapt_put_u32_dec(DIGAOS_SSOT_SOC_COUNT);
    digaos_uart0_puts(" trains=");
    adapt_put_u32_dec(DIGAOS_SSOT_TRAIN_COUNT);
    digaos_uart0_puts("\r\n");

    for (size_t i = 0u; i < DIGAOS_SSOT_MODEL_COUNT; ++i) {
        const digaos_model_entry_t *m = &k_digaos_ssot_models[i];
        if (has_filter &&
            !adapt_contains_ci(m->model_id, arg) &&
            !adapt_contains_ci(m->series, arg)) {
            continue;
        }
        const digaos_board_entry_t *b =
            (m->board_idx < DIGAOS_SSOT_BOARD_COUNT) ? &k_digaos_ssot_boards[m->board_idx] : NULL;
        digaos_uart0_puts("  ");
        digaos_uart0_puts(m->model_id);
        digaos_uart0_puts(" [");
        digaos_uart0_puts(m->series);
        digaos_uart0_puts("] ");
        digaos_uart0_puts((b != NULL) ? b->soc_id : "unknown_soc");
        digaos_uart0_puts(" flash=");
        adapt_put_u32_dec((b != NULL) ? (b->flash_bytes / (1024UL * 1024UL)) : 0UL);
        digaos_uart0_puts("MiB\r\n");
        ++matches;
    }
    return matches > 0u;
}

bool digaos_cmd_profile(const char *arg) {
    while ((arg != NULL) && (*arg == ' ')) {
        ++arg;
    }
    if ((arg == NULL) || (*arg == '\0')) {
        digaos_uart0_puts("[PROFILE] usage: profile <model>\r\n");
        return false;
    }
    const digaos_hw_probe_t probe = { arg, 0UL, 0u, NULL };
    digaos_hw_plan_t plan;
    if (!digaos_resolve_hw_adaptation(&probe, &plan)) {
        digaos_uart0_puts("[PROFILE] Unknown DIGA model: ");
        digaos_uart0_puts(arg);
        digaos_uart0_puts("\r\n");
        return false;
    }
    print_plan_details("[PROFILE]", &plan);
    return true;
}

bool digaos_cmd_board(const char *arg) {
    (void)arg;
    const digaos_hw_plan_t *p = digaos_adapt_active_plan();
    if ((p == NULL) || (p->model == NULL)) {
        return false;
    }
    print_plan_details("[BOARD]", p);
    if (p->board != NULL) {
        digaos_uart0_puts("[BOARD] caps p7501=");
        digaos_uart0_puts((p->board->p7501_present != 0u) ? "YES" : "NO");
        digaos_uart0_puts(" hdd=");
        digaos_uart0_puts((p->board->has_hdd != 0u) ? "YES" : "NO");
        digaos_uart0_puts(" sd=");
        digaos_uart0_puts((p->board->has_sd != 0u) ? "YES" : "NO");
        digaos_uart0_puts(" flash_bytes=");
        adapt_put_hex_u32(p->board->flash_bytes);
        digaos_uart0_puts(" lethal_guard=ON\r\n");
    }
    return true;
}

bool digaos_cmd_adapt(const char *arg) {
    while ((arg != NULL) && (*arg == ' ')) {
        ++arg;
    }
    if ((arg == NULL) || (*arg == '\0')) {
        const digaos_hw_plan_t *cur = digaos_adapt_active_plan();
        if (cur == NULL) {
            return false;
        }
        print_plan_details("[ADAPT]", cur);
        return true;
    }
    if (!digaos_adapt_set_active_model(arg, 0UL, 0u)) {
        digaos_uart0_puts("[ADAPT] Unsupported model: ");
        digaos_uart0_puts(arg);
        digaos_uart0_puts("\r\n");
        return false;
    }
    print_plan_details("[ADAPT]", digaos_adapt_active_plan());
    return true;
}
