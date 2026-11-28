/**
 * @file digaos_shell_video_cmds.c
 * @brief Video AIOF/TBC/AVDD/IC3001, VFD, and root console shell commands for `DigaOS`.
 *
 * HARDWARE-INTEROPERABILITY PROTOTYPE -- NOT LEGALLY CLEAN-ROOM.
 *
 * @standard ISO/IEC 9899:2011 (C11)
 */

#include "kernel/digaos_shell_internal.h"

static bool digaos_apply_standard_and_vfd(digaos_tv_system_t sys, const char *vfd_label, const char *msg) {
    const bool ok = digaos_aiof_apply_tbc_profile(sys, false, true);
    if (ok) {
        (void)digaos_tbus_send_vfd_text(vfd_label);
        digaos_uart0_puts(msg);
    }
    return ok;
}

static bool digaos_probe_log_step(digaos_board_video_ic_t ic, const char *addr8_label) {
    uint8_t detected_addr8 = 0u;
    if (!digaos_iic_probe_ic3001(ic, &detected_addr8)) {
        return false;
    }
    if (ic == DIGAOS_VIDEO_IC_C1AB2379_EC) {
        digaos_uart0_puts("[DIGAOS] IC3001_PROBE=C1AB2379_0x94\n");
    } else if (detected_addr8 == AM34_DIGAOS_IC3001_BR_BH7629_ADDR8_H) {
        digaos_uart0_puts("[DIGAOS] IC3001_PROBE=BH7629KS2_0x92\n");
    } else {
        digaos_uart0_puts(addr8_label);
    }
    return true;
}

bool digaos_shcmd_ntsc(const char *arg) {
    (void)arg;
    return digaos_apply_standard_and_vfd(DIGAOS_TV_NTSC, "NTSC", "[DIGAOS] TV=NTSC TBC=ON\n");
}

bool digaos_shcmd_palm(const char *arg) {
    (void)arg;
    return digaos_apply_standard_and_vfd(DIGAOS_TV_PAL_M, "PAL-M", "[DIGAOS] TV=PAL-M TBC=ON\n");
}

bool digaos_shcmd_pal(const char *arg) {
    (void)arg;
    return digaos_apply_standard_and_vfd(DIGAOS_TV_PAL, "PAL", "[DIGAOS] TV=PAL TBC=ON\n");
}

bool digaos_shcmd_secam(const char *arg) {
    (void)arg;
    (void)probe_tbc_aiof_baseline(DIGAOS_TV_SECAM);
    return digaos_apply_standard_and_vfd(DIGAOS_TV_SECAM, "SECAM", "[DIGAOS] TV=SECAM TBC=PROBE\n");
}

bool digaos_shcmd_tbc_on(const char *arg) {
    (void)arg;
    const bool ok = digaos_aiof_apply_tbc_profile(DIGAOS_TV_NTSC, true, true);
    if (ok) {
        digaos_uart0_puts("[DIGAOS] TBC=NONSTD+MVAGC ON\n");
    }
    return ok;
}

bool digaos_shcmd_tbc_off(const char *arg) {
    (void)arg;
    const bool ok = digaos_aiof_apply_tbc_profile(DIGAOS_TV_NTSC, false, false);
    if (ok) {
        digaos_uart0_puts("[DIGAOS] TBC=BYPASS\n");
    }
    return ok;
}

bool digaos_shcmd_video_br(const char *arg) {
    (void)arg;
    const bool ok = digaos_video_bringup_board(
        DIGAOS_VIDEO_IC_BH7629KS2_BR_NA, DIGAOS_TV_NTSC, false, true
    );
    if (ok) {
        digaos_uart0_puts("[DIGAOS] VIDEO=BH7629KS2_0x90 NTSC\n");
    }
    return ok;
}

bool digaos_shcmd_video_ec(const char *arg) {
    (void)arg;
    const bool ok = digaos_video_bringup_board(
        DIGAOS_VIDEO_IC_C1AB2379_EC, DIGAOS_TV_PAL, false, true
    );
    if (ok) {
        digaos_uart0_puts("[DIGAOS] VIDEO=C1AB2379_0x94 PAL\n");
    }
    return ok;
}

bool digaos_shcmd_video_probe(const char *arg) {
    (void)arg;
    if (digaos_probe_log_step(DIGAOS_VIDEO_IC_BH7629KS2_BR_NA, "[DIGAOS] IC3001_PROBE=BH7629KS2_0x90\n")) {
        return true;
    }
    if (digaos_probe_log_step(DIGAOS_VIDEO_IC_C1AB2379_EC, "[DIGAOS] IC3001_PROBE=C1AB2379_0x94\n")) {
        return true;
    }
    digaos_uart0_puts("[DIGAOS] IC3001_PROBE=NONE\n");
    return false;
}

bool digaos_shcmd_dac_on(const char *arg) {
    (void)arg;
    const bool ok = digaos_avdd_configure_output(DIGAOS_TV_NTSC, true);
    if (ok) {
        digaos_uart0_puts("[DIGAOS] AVDD_DAC=ON\n");
    }
    return ok;
}

bool digaos_shcmd_dac_off(const char *arg) {
    (void)arg;
    const bool ok = digaos_avdd_configure_output(DIGAOS_TV_NTSC, false);
    if (ok) {
        digaos_uart0_puts("[DIGAOS] AVDD_DAC=MUTED\n");
    }
    return ok;
}

bool digaos_shcmd_colorbar_on(const char *arg) {
    (void)arg;
    const bool ok = digaos_avdd_set_colorbar(true);
    if (ok) {
        digaos_uart0_puts("[DIGAOS] AVDD_COLORBAR=ON\n");
    }
    return ok;
}

bool digaos_shcmd_colorbar_off(const char *arg) {
    (void)arg;
    const bool ok = digaos_avdd_set_colorbar(false);
    if (ok) {
        digaos_uart0_puts("[DIGAOS] AVDD_COLORBAR=OFF\n");
    }
    return ok;
}

bool digaos_shcmd_vfd(const char *arg) {
    const bool ok = digaos_tbus_send_vfd_text(arg);
    if (ok) {
        digaos_uart0_puts("[DIGAOS] VFD OK\n");
    }
    return ok;
}

bool digaos_shcmd_video_gpio(const char *arg) {
    (void)arg;
    const bool ok = digaos_video_bringup_board(
        DIGAOS_VIDEO_IC_BH7629KS2_GPIO_M6930LB, DIGAOS_TV_NTSC, false, true
    );
    if (ok) {
        digaos_uart0_puts("[DIGAOS] VIDEO=BH7629KS2_GPIO_M6930LB NTSC_525_60 XTAL=3579545Hz\n");
    }
    return ok;
}

bool digaos_shcmd_video_status(const char *arg) {
    (void)arg;
    digaos_video_status_t vst;
    if (!digaos_video_inspect_status(&vst)) {
        return false;
    }
    digaos_uart0_puts("[DIGAOS] VIDEO_STATUS aiof=");
    digaos_put_hex_u16(vst.aiof_vmodesel);
    digaos_uart0_puts(" cont=");
    digaos_put_hex_u16(vst.aiof_cont);
    digaos_uart0_puts(" clk=");
    digaos_put_hex_u16(vst.avdd_clk);
    digaos_uart0_puts(" dac=");
    digaos_put_hex_u16(vst.avdd_dacout1);
    digaos_uart0_puts(" size=");
    digaos_put_hex_u32(vst.avdd_active_size);
    digaos_uart0_puts(vst.dac_unmuted ? " state=UNMUTED\n" : " state=MUTED\n");
    return true;
}

bool digaos_shcmd_root_tui(const char *arg) {
    (void)arg;
    uint16_t d1 = 0U, d3 = 0U, d4 = 0U, d5 = 0U;
    uint16_t vm0 = 0U, vm2 = 0U, vm5 = 0U, aiof2c = 0U, aiof64 = 0U;
    (void)am34_mmio_read16(AM34_DIGAOS_AVDD_BASE + AM34_DIGAOS_AVDD_REAL_DACOUT1_OFF, &d1);
    (void)am34_mmio_read16(AM34_DIGAOS_AVDD_BASE + AM34_DIGAOS_AVDD_REAL_DACOUT3_OFF, &d3);
    (void)am34_mmio_read16(AM34_DIGAOS_AVDD_BASE + AM34_DIGAOS_AVDD_REAL_DACOUT4_OFF, &d4);
    (void)am34_mmio_read16(AM34_DIGAOS_AVDD_BASE + AM34_DIGAOS_AVDD_REAL_DACOUT5_OFF, &d5);
    (void)am34_mmio_read16(AM34_DIGAOS_AVDD_BASE + AM34_DIGAOS_AVDD_REAL_VOUTMODE0_OFF, &vm0);
    (void)am34_mmio_read16(AM34_DIGAOS_AVDD_BASE + AM34_DIGAOS_AVDD_REAL_VOUTMODE2_OFF, &vm2);
    (void)am34_mmio_read16(AM34_DIGAOS_AVDD_BASE + AM34_DIGAOS_AVDD_REAL_VOUTMODE5_OFF, &vm5);
    (void)am34_mmio_read16(AM34_DIGAOS_AIOF_BASE + AM34_DIGAOS_AIOF_FS0_OFF, &aiof2c);
    (void)am34_mmio_read16(AM34_DIGAOS_AIOF_BASE + AM34_DIGAOS_AIOF_YC3_OFF, &aiof64);
    const digaos_hw_plan_t *active = digaos_adapt_active_plan();
    const char *model_label =
        ((active != NULL) && (active->model != NULL)) ? active->model->model_id : "UNADAPTED";
    digaos_uart0_puts("\n+==============================================================+\n");
    digaos_uart0_puts("|  DigaOS ");
    digaos_uart0_puts(model_label);
    digaos_uart0_puts(" ROOT HARDWARE CONSOLE\n");
    digaos_uart0_puts("+--------------------------------------------------------------+\n");
    digaos_uart0_puts("| [AIOF TBC]  FS0(0x2C)="); digaos_put_hex_u16(aiof2c);
    digaos_uart0_puts("  YC3(0x64)="); digaos_put_hex_u16(aiof64);
    digaos_uart0_puts(" [TBC=");
    digaos_uart0_puts(((aiof64 & (uint16_t)AM34_DIGAOS_AIOF_YC3_MVAGC_TBC) != 0) ? "ON " : "OFF");
    digaos_uart0_puts("]   |\n");
    digaos_uart0_puts("| [AVDEC DAC] D1="); digaos_put_hex_u16(d1);
    digaos_uart0_puts(" D3="); digaos_put_hex_u16(d3);
    digaos_uart0_puts(" D4="); digaos_put_hex_u16(d4);
    digaos_uart0_puts(" D5="); digaos_put_hex_u16(d5);
    digaos_uart0_puts("  |\n");
    digaos_uart0_puts("| [VOUTMODE]  VM0="); digaos_put_hex_u16(vm0);
    digaos_uart0_puts(" VM2="); digaos_put_hex_u16(vm2);
    digaos_uart0_puts(" VM5="); digaos_put_hex_u16(vm5);
    digaos_uart0_puts("             |\n");
    digaos_uart0_puts("+--------------------------------------------------------------+\n");
    digaos_uart0_puts("| ROOT ACTIONS: vhs | ntsc | palm | tbc on | dac on | video br |\n");
    digaos_uart0_puts("|   DIRECT HW : peek <va> | poke16 <va> <u16> | vfd <7ch>      |\n");
    digaos_uart0_puts("+==============================================================+\n");
    return true;
}

bool digaos_shcmd_vhs_preset(const char *arg) {
    (void)arg;
    const bool ok1 = digaos_aiof_apply_tbc_profile(DIGAOS_TV_NTSC, true, true);
    const bool ok2 = digaos_iic5_init_m6930lb_av();
    const bool ok3 = digaos_avdd_configure_output(DIGAOS_TV_NTSC, true);
    (void)digaos_tbus_send_vfd_text("VHS TBC");
    digaos_uart0_puts("[DIGAOS][ROOT] VHS preset applied: AIOF_FS0=0xC0F0 YC3=0x0020(TBC ON) BH7629=0x63 DAC=ON\n");
    return ok1 && ok2 && ok3;
}
