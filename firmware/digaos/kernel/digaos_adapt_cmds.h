/**
 * @file digaos_adapt_cmds.h
 * @brief Hardware-Adaptive `DIGAOS>` Shell Commands (`models`, `profile`, `board`, `adapt`).
 *
 * HARDWARE-INTEROPERABILITY PROTOTYPE -- NOT LEGALLY CLEAN-ROOM.
 *
 * @standard ISO/IEC 9899:2011 (C11)
 */

#ifndef PANADIGA_DIGAOS_ADAPT_CMDS_H
#define PANADIGA_DIGAOS_ADAPT_CMDS_H

#include "hal/digaos_hw_adapt.h"

#include <stdbool.h>

#ifdef __cplusplus
extern "C" {
#endif

/** Interactive shell command: `models` / `models <series>` (`89` SSOT DIGA models). */
bool digaos_cmd_models(const char *arg);

/** Interactive shell command: `profile <model>` (read-only SSOT model/board/NOR lookup). */
bool digaos_cmd_profile(const char *arg);

/** Interactive shell command: `board` (active adapted board, SoC isolation & BGO aperture). */
bool digaos_cmd_board(const char *arg);

/** Interactive shell command: `adapt` / `adapt <model>` (switch or inspect active hardware plan). */
bool digaos_cmd_adapt(const char *arg);

#ifdef __cplusplus
}
#endif

#endif /* PANADIGA_DIGAOS_ADAPT_CMDS_H */
