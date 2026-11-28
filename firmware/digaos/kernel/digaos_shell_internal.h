/**
 * @file digaos_shell_internal.h
 * @brief Internal shared formatting helpers and modular shell command handlers for `DigaOS`.
 *
 * HARDWARE-INTEROPERABILITY PROTOTYPE -- NOT LEGALLY CLEAN-ROOM.
 *
 * @standard ISO/IEC 9899:2011 (C11)
 */

#ifndef PANADIGA_DIGAOS_SHELL_INTERNAL_H
#define PANADIGA_DIGAOS_SHELL_INTERNAL_H

#include "drivers/digaos_drivers.h"
#include "kernel/digaos_adapt_cmds.h"

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

void digaos_put_hex_u32(uint32_t val);
void digaos_put_hex_u16(uint16_t val);
void digaos_put_u16_dec(uint16_t val);
bool digaos_parse_hex_u32(const char *s, uint32_t *out_val, const char **out_rest);

bool digaos_shcmd_status(const char *arg);
bool digaos_shcmd_bootmap(const char *arg);
bool digaos_shcmd_fpc(const char *arg);
bool digaos_shcmd_provision(const char *arg);
bool digaos_shcmd_sd(const char *arg);
bool digaos_shcmd_bgo(const char *arg);
bool digaos_shcmd_ssot(const char *arg);
bool digaos_shcmd_menus(const char *arg);
bool digaos_shcmd_themes(const char *arg);
bool digaos_shcmd_power(const char *arg);
bool digaos_shcmd_targets(const char *arg);
bool digaos_shcmd_wdt(const char *arg);
bool digaos_shcmd_sata(const char *arg);
bool digaos_shcmd_odd(const char *arg);
bool digaos_shcmd_peek(const char *arg);
bool digaos_shcmd_poke16(const char *arg);
bool digaos_shcmd_poke32(const char *arg);

bool digaos_shcmd_ntsc(const char *arg);
bool digaos_shcmd_palm(const char *arg);
bool digaos_shcmd_pal(const char *arg);
bool digaos_shcmd_secam(const char *arg);
bool digaos_shcmd_tbc_on(const char *arg);
bool digaos_shcmd_tbc_off(const char *arg);
bool digaos_shcmd_video_br(const char *arg);
bool digaos_shcmd_video_ec(const char *arg);
bool digaos_shcmd_video_probe(const char *arg);
bool digaos_shcmd_video_gpio(const char *arg);
bool digaos_shcmd_video_status(const char *arg);
bool digaos_shcmd_dac_on(const char *arg);
bool digaos_shcmd_dac_off(const char *arg);
bool digaos_shcmd_colorbar_on(const char *arg);
bool digaos_shcmd_colorbar_off(const char *arg);
bool digaos_shcmd_vfd(const char *arg);
bool digaos_shcmd_root_tui(const char *arg);
bool digaos_shcmd_vhs_preset(const char *arg);

#endif /* PANADIGA_DIGAOS_SHELL_INTERNAL_H */
