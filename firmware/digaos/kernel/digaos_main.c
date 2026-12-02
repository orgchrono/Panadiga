/**
 * @file digaos_main.c
 * @brief `DigaOS` (`M0 -> M3` Bring-Up + Declarative SSOT Menu/Theme/Power/Multi-SoC Shell) Entrypoint.
 *
 * HARDWARE-INTEROPERABILITY PROTOTYPE -- NOT LEGALLY CLEAN-ROOM.
 *
 * Absorbs `SW_GUARDS`, `DIGAOS_TV_SECAM`, and `probe_tbc_aiof_baseline` from retired `blackbox-fw`.
 *
 * @standard ISO/IEC 9899:2011 (C11)
 */

#include "kernel/digaos_shell_internal.h"

#include <string.h>

typedef bool (*digaos_cmd_handler_fn)(const char *arg);

typedef struct digaos_shell_cmd {
    const char *name;
    const char *arg_hint;
    digaos_cmd_handler_fn handler;
    bool requires_am34_mmio;
} digaos_shell_cmd_t;

static bool cmd_help(const char *arg);

static const digaos_shell_cmd_t k_shell_cmds[] = {
    { "help",         NULL,              cmd_help,                  false },
    { "root",         NULL,              digaos_shcmd_root_tui,     true  },
    { "tui",          NULL,              digaos_shcmd_root_tui,     true  },
    { "vhs",          NULL,              digaos_shcmd_vhs_preset,   true  },
    { "status",       NULL,              digaos_shcmd_status,       true  },
    { "bootmap",      NULL,              digaos_shcmd_bootmap,      true  },
    { "fpc",          NULL,              digaos_shcmd_fpc,          true  },
    { "ntsc",         NULL,              digaos_shcmd_ntsc,         true  },
    { "palm",         NULL,              digaos_shcmd_palm,         true  },
    { "pal",          NULL,              digaos_shcmd_pal,          true  },
    { "secam",        NULL,              digaos_shcmd_secam,        true  },
    { "tbc on",       NULL,              digaos_shcmd_tbc_on,       true  },
    { "tbc off",      NULL,              digaos_shcmd_tbc_off,      true  },
    { "video br",     NULL,              digaos_shcmd_video_br,     true  },
    { "video ec",     NULL,              digaos_shcmd_video_ec,     true  },
    { "video gpio",   NULL,              digaos_shcmd_video_gpio,   true  },
    { "video probe",  NULL,              digaos_shcmd_video_probe,  true  },
    { "video status", NULL,              digaos_shcmd_video_status, true  },
    { "dac on",       NULL,              digaos_shcmd_dac_on,       true  },
    { "dac off",      NULL,              digaos_shcmd_dac_off,      true  },
    { "colorbar on",  NULL,              digaos_shcmd_colorbar_on,  true  },
    { "colorbar off", NULL,              digaos_shcmd_colorbar_off, true  },
    { "provision",    NULL,              digaos_shcmd_provision,    true  },
    { "sd",           NULL,              digaos_shcmd_sd,           true  },
    { "bgo",          NULL,              digaos_shcmd_bgo,          true  },
    { "ssot",         NULL,              digaos_shcmd_ssot,         false },
    { "menus",        NULL,              digaos_shcmd_menus,        false },
    { "themes",       NULL,              digaos_shcmd_themes,       false },
    { "power",        NULL,              digaos_shcmd_power,        false },
    { "targets",      NULL,              digaos_shcmd_targets,      false },
    { "models ",      "models <series>", digaos_cmd_models,         false },
    { "models",       NULL,              digaos_cmd_models,         false },
    { "profile ",     "profile <model>", digaos_cmd_profile,        false },
    { "board",        NULL,              digaos_cmd_board,          false },
    { "adapt ",       "adapt <model>",   digaos_cmd_adapt,          false },
    { "adapt",        NULL,              digaos_cmd_adapt,          false },
    { "wdt",          NULL,              digaos_shcmd_wdt,          true  },
    { "sata",         NULL,              digaos_shcmd_sata,         true  },
    { "odd",          NULL,              digaos_shcmd_odd,          true  },
    { "peek ",        "<addr>",          digaos_shcmd_peek,         true  },
    { "poke16 ",      "<addr> <u16>",    digaos_shcmd_poke16,       true  },
    { "poke32 ",      "<addr> <u32>",    digaos_shcmd_poke32,       true  },
    { "vfd ",         "<7ch>",           digaos_shcmd_vfd,          true  },
};

static bool cmd_help(const char *arg) {
    (void)arg;
    digaos_uart0_puts("[DIGAOS] cmds:");
    for (size_t i = 0u; i < (sizeof(k_shell_cmds) / sizeof(k_shell_cmds[0])); ++i) {
        (void)digaos_uart0_putc(' ');
        digaos_uart0_puts(k_shell_cmds[i].name);
        if (k_shell_cmds[i].arg_hint != NULL) {
            digaos_uart0_puts(k_shell_cmds[i].arg_hint);
        }
    }
    (void)digaos_uart0_putc('\n');
    return true;
}

bool digaos_shell_exec_line(const char *line) {
    if ((line == NULL) || (*line == '\0')) {
        digaos_uart0_puts("[DIGAOS] ERR unknown cmd\n");
        return false;
    }
    for (size_t i = 0u; i < (sizeof(k_shell_cmds) / sizeof(k_shell_cmds[0])); ++i) {
        const digaos_shell_cmd_t *cmd = &k_shell_cmds[i];
        const char *matched_arg = NULL;
        bool matched = false;
        if (cmd->arg_hint != NULL) {
            const size_t prefix_len = strlen(cmd->name);
            if (strncmp(line, cmd->name, prefix_len) == 0) {
                matched = true;
                matched_arg = line + prefix_len;
            }
        } else if (strcmp(line, cmd->name) == 0) {
            matched = true;
        }
        if (matched) {
            if (cmd->requires_am34_mmio) {
                const digaos_hw_plan_t *active = digaos_adapt_active_plan();
                if ((active == NULL) || !active->allow_am34_mmio) {
                    digaos_uart0_puts("[DIGAOS] ERR AM34_MMIO_ISOLATED\n");
                    return false;
                }
            }
            return cmd->handler(matched_arg);
        }
    }
    digaos_uart0_puts("[DIGAOS] ERR unknown cmd\n");
    return false;
}

#define DIGAOS_SHELL_IDLE_KEEPALIVE_POLLS 65536UL

void digaos_shell_init(digaos_shell_state_t *st) {
    if (st == NULL) {
        return;
    }
    memset(st, 0, sizeof(*st));
}

bool digaos_shell_poll_once(digaos_shell_state_t *st, bool *out_cmd_ran) {
    if (out_cmd_ran != NULL) {
        *out_cmd_ran = false;
    }
    if (st == NULL) {
        return false;
    }
    char ch = '\0';
    if (digaos_uart0_try_getc(&ch)) {
        st->idle_ticks = 0UL;
        if ((ch == '\r') || (ch == '\n')) {
            (void)digaos_uart0_putc('\n');
            if (st->len > 0u) {
                st->line[st->len] = '\0';
                (void)digaos_shell_exec_line(st->line);
                st->len = 0u;
                st->line[0] = '\0';
                if (out_cmd_ran != NULL) {
                    *out_cmd_ran = true;
                }
            }
            digaos_uart0_puts(DIGAOS_PROMPT " ");
        } else if ((ch == '\b') || ((uint8_t)ch == 0x7Fu)) {
            if (st->len > 0u) {
                st->len -= 1u;
                st->line[st->len] = '\0';
                digaos_uart0_puts("\b \b");
            }
        } else if (((uint8_t)ch >= 0x20u) && ((uint8_t)ch <= 0x7Eu) &&
                   ((st->len + 1u) < DIGAOS_SHELL_LINE_CAP)) {
            st->line[st->len] = ch;
            st->len += 1u;
            st->line[st->len] = '\0';
            (void)digaos_uart0_putc(ch);
        }
        return true;
    }

    st->idle_ticks += 1UL;
    if (st->idle_ticks >= DIGAOS_SHELL_IDLE_KEEPALIVE_POLLS) {
        st->idle_ticks = 0UL;
        const digaos_hw_plan_t *active = digaos_adapt_active_plan();
        if ((active != NULL) && active->allow_am34_mmio && digaos_tbus_send_keepalive_255s()) {
            st->keepalives_sent += 1UL;
        }
    }
    return false;
}

void digaos_kernel_entry_once(void) {
    digaos_uart0_init();
    const digaos_hw_plan_t *active = digaos_adapt_active_plan();
    if ((active == NULL) || !active->allow_am34_mmio) {
        digaos_uart0_puts("[DIGAOS] UNVERIFIED_MMIO target: skipping AM34 MMIO bring-up\n");
        digaos_uart0_puts(DIGAOS_PROMPT " ");
        return;
    }
    digaos_uart0_puts("\n[DIGAOS] Booting DigaOS in SDRAM (SA0..SA10 IPL RO E05)\n");
    digaos_uart0_puts("SW_GUARDS: 0xC000100C=LOCKED 0xDC0F0000=LOCKED IPL_RO=LOCKED\n");
    (void)probe_tbc_aiof_baseline(DIGAOS_TV_NTSC);

    digaos_board_video_ic_t boot_ic = DIGAOS_VIDEO_IC_BH7629KS2_GPIO_M6930LB;
    const bool tbus_ok = digaos_tbus_send_keepalive_255s();
    const bool vfd_ok = digaos_tbus_send_vfd_text("DIGAOS");
    const bool video_ok = digaos_video_auto_bringup(DIGAOS_TV_NTSC, &boot_ic);

    uint32_t ch1_wait_ms = 0u;
    const bool davis_ok = digaos_davis_reset_and_wait_ready(true, &ch1_wait_ms);

    if (tbus_ok && vfd_ok && video_ok && davis_ok && (ch1_wait_ms == DIGAOS_SATA_BRIDGE_WAIT_MS)) {
        digaos_uart0_puts(
            (boot_ic == DIGAOS_VIDEO_IC_BH7629KS2_GPIO_M6930LB)
                ? "[DIGAOS] M0..M3 bring-up OK (TV=NTSC, IC3001=GPIO_M6930LB, SATA_WAIT=300ms, IPL=RO_E05)\n"
                : "[DIGAOS] M0..M3 bring-up OK (TV=NTSC, SATA_WAIT=300ms, IPL=RO_E05)\n"
        );
    } else {
        digaos_uart0_puts("[DIGAOS] WARN: Peripheral bring-up incomplete\n");
    }
    digaos_uart0_puts(DIGAOS_PROMPT " ");
}

void digaos_kernel_entry(void) {
    (void)digaos_adapt_set_active_model("DMR-EH55", 0UL, 0u);
    digaos_kernel_entry_once();
#if !defined(PANADIGA_DIGAOS_HOST_TEST) || (PANADIGA_DIGAOS_HOST_TEST == 0)
    digaos_shell_state_t shell;
    digaos_shell_init(&shell);
    for (;;) {
        (void)digaos_shell_poll_once(&shell, NULL);
    }
#endif
}
