/**
 * @file digaos_shell_io_cmds.c
 * @brief System status, SSOT inspection, storage/BGO, and guarded MMIO shell commands for `DigaOS`.
 *
 * HARDWARE-INTEROPERABILITY PROTOTYPE -- NOT LEGALLY CLEAN-ROOM.
 *
 * @standard ISO/IEC 9899:2011 (C11)
 */

#include "kernel/digaos_shell_internal.h"

#include <string.h>

void digaos_put_hex_u32(uint32_t val) {
    static const char k_hex[] = "0123456789ABCDEF";
    digaos_uart0_puts("0x");
    for (int shift = 28; shift >= 0; shift -= 4) {
        (void)digaos_uart0_putc(k_hex[(val >> (uint32_t)shift) & 0x0FUL]);
    }
}

void digaos_put_hex_u16(uint16_t val) {
    static const char k_hex[] = "0123456789ABCDEF";
    digaos_uart0_puts("0x");
    for (int shift = 12; shift >= 0; shift -= 4) {
        (void)digaos_uart0_putc(k_hex[(val >> (uint16_t)shift) & 0x000FU]);
    }
}

void digaos_put_u16_dec(uint16_t val) {
    char buf[8];
    size_t idx = 0u;
    if (val == 0u) {
        (void)digaos_uart0_putc('0');
        return;
    }
    uint16_t tmp = val;
    while ((tmp > 0u) && (idx < sizeof(buf))) {
        buf[idx++] = (char)('0' + (tmp % 10u));
        tmp = (uint16_t)(tmp / 10u);
    }
    while (idx > 0u) {
        (void)digaos_uart0_putc(buf[--idx]);
    }
}

bool digaos_parse_hex_u32(const char *s, uint32_t *out_val, const char **out_rest) {
    if ((s == NULL) || (out_val == NULL)) {
        return false;
    }
    while (*s == ' ') {
        ++s;
    }
    if ((s[0] == '0') && ((s[1] == 'x') || (s[1] == 'X'))) {
        s += 2;
    }
    uint32_t acc = 0UL;
    size_t digits = 0u;
    while (*s != '\0' && *s != ' ') {
        const char ch = *s;
        uint32_t nib = 0UL;
        if ((ch >= '0') && (ch <= '9')) {
            nib = (uint32_t)(ch - '0');
        } else if ((ch >= 'a') && (ch <= 'f')) {
            nib = 10UL + (uint32_t)(ch - 'a');
        } else if ((ch >= 'A') && (ch <= 'F')) {
            nib = 10UL + (uint32_t)(ch - 'A');
        } else {
            return false;
        }
        if (digits >= 8u) {
            return false;
        }
        acc = (acc << 4u) | nib;
        ++digits;
        ++s;
    }
    if (digits == 0u) {
        return false;
    }
    *out_val = acc;
    if (out_rest != NULL) {
        while (*s == ' ') {
            ++s;
        }
        *out_rest = s;
    }
    return true;
}

static bool digaos_provision_noop_writer(
    uint32_t start_lba,
    uint32_t sector_count,
    uint32_t stage_tag,
    void *ctx
) {
    (void)start_lba;
    (void)sector_count;
    (void)stage_tag;
    (void)ctx;
    return true;
}

bool digaos_shcmd_status(const char *arg) {
    (void)arg;
    digaos_uart0_puts("[DIGAOS] HAL=AM34 IPL=RO_E05 VIDEO=AIOF+AVDD+IC3001 TBUS=BR_SAFE SATA=300ms\n");
    digaos_uart0_puts("SW_GUARDS: 0xC000100C=LOCKED 0xDC0F0000=LOCKED IPL_RO=LOCKED\n");
    return true;
}

bool digaos_shcmd_provision(const char *arg) {
    (void)arg;
    digaos_storage_plan_t plan;
    digaos_provision_stage_t last_stage = DIGAOS_PROV_STAGE_M_FIRM;
    if (!digaos_storage_plan_compute(488281250UL, 0x00645048UL, 0x32873975UL, &plan)) {
        return false;
    }
    if (!digaos_storage_provision_execute(&plan, digaos_provision_noop_writer, NULL, &last_stage)) {
        return false;
    }
    digaos_uart0_puts("[DIGAOS] PROVISION PLAN OK\n");
    return true;
}

bool digaos_shcmd_sd(const char *arg) {
    (void)arg;
    digaos_sdcd_status_t sd;
    if (!digaos_sdcd_probe_status(&sd)) {
        return false;
    }
    digaos_uart0_puts("[DIGAOS] SDCD bus=");
    digaos_uart0_puts(sd.bus_width_4bit ? "4BIT" : "1BIT");
    digaos_uart0_puts(" ctrl=");
    digaos_put_hex_u32(sd.ctrl_reg);
    digaos_uart0_puts(" cfg=");
    digaos_put_hex_u32(sd.bus_cfg_reg);
    digaos_uart0_putc('\n');
    return true;
}

bool digaos_shcmd_bgo(const char *arg) {
    (void)arg;
    const digaos_hw_plan_t *plan = digaos_adapt_active_plan();
    digaos_unbrick_status_t st;
    if ((plan == NULL) || !plan->allow_am34_mmio ||
        !digaos_nor_inspect_aperture(&plan->bgo, &st)) {
        digaos_uart0_puts("[DIGAOS] ERR BGO_UNAVAILABLE_FOR_MODEL\n");
        return false;
    }
    digaos_uart0_puts("[DIGAOS] BGO p1_sa=");
    if (st.bgo_p1_sa == 0xFFFFu) {
        digaos_uart0_puts("NONE");
    } else {
        digaos_put_u16_dec(st.bgo_p1_sa);
    }
    digaos_uart0_puts(" p2=");
    digaos_put_u16_dec(st.bgo_p2_count);
    digaos_uart0_puts(" erased=");
    digaos_put_u16_dec(st.bgo_erased_count);
    digaos_uart0_puts(" sa11=");
    digaos_uart0_puts(st.sa11_is_erased ? "FF" : (st.sa11_has_autoboot_capsule ? "NAUT" : "USED"));
    digaos_uart0_puts(" eemul1284=");
    digaos_uart0_puts(st.eemul_has_1284 ? "1" : "0");
    digaos_uart0_puts(" nor_autoboot=");
    digaos_uart0_puts(st.nor_autoboot_ready ? "READY\n" : "NO\n");
    return true;
}

bool digaos_shcmd_ssot(const char *arg) {
    (void)arg;
    digaos_uart0_puts("[DIGAOS] SSOT=" DIGAOS_SSOT_CONTRACT_HASH_STR " IPL_RO=E05\n");
    return true;
}

bool digaos_shcmd_menus(const char *arg) {
    (void)arg;
    digaos_uart0_puts("[DIGAOS] MENUS count=");
    digaos_put_u16_dec((uint16_t)DIGAOS_SSOT_MENU_COUNT);
    digaos_uart0_putc('\n');
    for (size_t i = 0u; i < DIGAOS_SSOT_MENU_COUNT; ++i) {
        const digaos_menu_t *m = &k_digaos_ssot_menus[i];
        digaos_uart0_puts("  menu=");
        digaos_uart0_puts(m->id);
        digaos_uart0_puts(" items=");
        digaos_put_u16_dec(m->item_count);
        digaos_uart0_putc('\n');
    }
    return true;
}

bool digaos_shcmd_themes(const char *arg) {
    (void)arg;
    for (size_t i = 0u; i < DIGAOS_SSOT_THEME_COUNT; ++i) {
        const digaos_theme_t *th = &k_digaos_ssot_themes[i];
        digaos_uart0_puts("[DIGAOS] THEME=");
        digaos_uart0_puts(th->id);
        digaos_uart0_puts(" bg=");
        digaos_put_hex_u16(th->bg_rgb565);
        digaos_uart0_puts(" fg=");
        digaos_put_hex_u16(th->fg_rgb565);
        digaos_uart0_puts(" contrast=");
        digaos_put_u16_dec((uint16_t)th->contrast_level);
        digaos_uart0_putc('\n');
    }
    return true;
}

bool digaos_shcmd_power(const char *arg) {
    (void)arg;
    for (size_t i = 0u; i < DIGAOS_SSOT_POWER_PROFILE_COUNT; ++i) {
        const digaos_power_profile_t *pp = &k_digaos_ssot_power_profiles[i];
        digaos_uart0_puts("[DIGAOS] POWER=");
        digaos_uart0_puts(pp->id);
        digaos_uart0_puts(" core=");
        digaos_uart0_puts(pp->soc_core_id);
        digaos_uart0_puts(" lethal_guard=");
        digaos_uart0_puts(pp->lethal_mmio_guard ? "1" : "0");
        digaos_uart0_puts(" ipl_ro=");
        digaos_uart0_puts(pp->ipl_ro_guard ? "1\n" : "0\n");
    }
    return true;
}

bool digaos_shcmd_targets(const char *arg) {
    (void)arg;
    for (size_t i = 0u; i < DIGAOS_SSOT_SOC_TARGET_COUNT; ++i) {
        const digaos_soc_target_t *t = &k_digaos_ssot_soc_targets[i];
        digaos_uart0_puts("[DIGAOS] TARGET=");
        digaos_uart0_puts(t->soc_core_id);
        digaos_uart0_puts(" isa=");
        digaos_uart0_puts(t->isa);
        digaos_uart0_puts(" state=");
        digaos_uart0_puts((t->mmio_verified && t->is_primary_executable) ? "ACTIVE_EXEC\n" : "UNVERIFIED_MMIO\n");
    }
    return true;
}

bool digaos_shcmd_wdt(const char *arg) {
    (void)arg;
    const bool ok = digaos_tbus_send_keepalive_255s();
    if (ok) {
        digaos_uart0_puts("[DIGAOS] TBUS 255s OK\n");
    }
    return ok;
}

bool digaos_shcmd_sata(const char *arg) {
    (void)arg;
    uint32_t waited_ms = 0u;
    const bool ok = digaos_davis_reset_and_wait_ready(true, &waited_ms);
    if (ok && (waited_ms == DIGAOS_SATA_BRIDGE_WAIT_MS)) {
        digaos_uart0_puts("[DIGAOS] DAVIS CH1 SATA OK\n");
        return true;
    }
    return false;
}

bool digaos_shcmd_bootmap(const char *arg) {
    (void)arg;
    digaos_uart0_puts("[DIGAOS] BOOTMAP TIER1=SD_DIGADIAG(0x50400000) TIER2=NOR_SA11_SA14(0x84040000,256K,NO_SD_UART=ON) TIER3=SATA_HDD(0x57000000,DUALBOOT)\n");
    digaos_uart0_puts("[DIGAOS] M6930LB XTAL_NTSC=3579545Hz XTAL_PALM=3575611Hz P7501=115200_8N1 NSW5V=HIZ_INPUT\n");
    return true;
}

bool digaos_shcmd_odd(const char *arg) {
    (void)arg;
    digaos_davis_status_t st;
    if (!digaos_davis_probe_channel(false, &st)) {
        return false;
    }
    digaos_uart0_puts("[DIGAOS] ODD=");
    if (st.state == DIGAOS_DAVIS_READY) {
        digaos_uart0_puts("READY");
    } else if (st.degraded_odd_bypass) {
        digaos_uart0_puts("DEGRADED_BYPASS");
    } else {
        digaos_uart0_puts("FAULT");
    }
    digaos_uart0_puts(" status=");
    digaos_put_hex_u16(st.status_word);
    digaos_uart0_putc('\n');
    return true;
}

bool digaos_shcmd_fpc(const char *arg) {
    (void)arg;
    digaos_uart0_puts("[DIGAOS] FPC=MN67788RA TX_BLOCKED=13(0xE3,0xF9,0xA9,0xFA) RX_0X7F=NON_FATAL WAKEUP=NORMAL_UION HAZARD=0x70 WDT=255s\n");
    return true;
}

bool digaos_shcmd_peek(const char *arg) {
    uint32_t addr = 0UL;
    const char *rest = NULL;
    if (!digaos_parse_hex_u32(arg, &addr, &rest) || (*rest != '\0')) {
        digaos_uart0_puts("[DIGAOS] ERR syntax: peek <addr_hex>\n");
        return false;
    }
    if (am34_mmio_is_forbidden(addr)) {
        digaos_uart0_puts("[DIGAOS] ERR BARRIER_LOCKED\n");
        return false;
    }
    if ((addr & 3UL) == 0UL) {
        uint32_t v32 = 0UL;
        if (!am34_mmio_read32(addr, &v32)) {
            digaos_uart0_puts("[DIGAOS] ERR BARRIER_LOCKED\n");
            return false;
        }
        digaos_uart0_puts("[DIGAOS] PEEK ");
        digaos_put_hex_u32(addr);
        digaos_uart0_putc('=');
        digaos_put_hex_u32(v32);
        digaos_uart0_putc('\n');
        return true;
    }
    if ((addr & 1UL) == 0UL) {
        uint16_t v16 = 0U;
        if (!am34_mmio_read16(addr, &v16)) {
            digaos_uart0_puts("[DIGAOS] ERR BARRIER_LOCKED\n");
            return false;
        }
        digaos_uart0_puts("[DIGAOS] PEEK ");
        digaos_put_hex_u32(addr);
        digaos_uart0_putc('=');
        digaos_put_hex_u16(v16);
        digaos_uart0_putc('\n');
        return true;
    }
    uint8_t v8 = 0U;
    if (!am34_mmio_read8(addr, &v8)) {
        digaos_uart0_puts("[DIGAOS] ERR BARRIER_LOCKED\n");
        return false;
    }
    digaos_uart0_puts("[DIGAOS] PEEK ");
    digaos_put_hex_u32(addr);
    digaos_uart0_putc('=');
    digaos_put_hex_u16((uint16_t)v8);
    digaos_uart0_putc('\n');
    return true;
}

static bool digaos_poke_checked(const char *arg, bool width32) {
    uint32_t addr = 0UL;
    uint32_t val = 0UL;
    const char *rest = NULL;
    const char *tail = NULL;
    if (!digaos_parse_hex_u32(arg, &addr, &rest) ||
        !digaos_parse_hex_u32(rest, &val, &tail) ||
        (*tail != '\0')) {
        digaos_uart0_puts("[DIGAOS] ERR syntax: poke <addr_hex> <val_hex>\n");
        return false;
    }
    if ((width32 && ((addr & 3UL) != 0UL)) || (!width32 && (((addr & 1UL) != 0UL) || (val > 0xFFFFUL)))) {
        digaos_uart0_puts("[DIGAOS] ERR ALIGN_OR_RANGE\n");
        return false;
    }
    const bool ok = width32 ? am34_mmio_write32(addr, val) : am34_mmio_write16(addr, (uint16_t)val);
    if (!ok) {
        digaos_uart0_puts("[DIGAOS] ERR BARRIER_LOCKED\n");
        return false;
    }
    digaos_uart0_puts("[DIGAOS] POKE OK\n");
    return true;
}

bool digaos_shcmd_poke16(const char *arg) {
    return digaos_poke_checked(arg, false);
}

bool digaos_shcmd_poke32(const char *arg) {
    return digaos_poke_checked(arg, true);
}
