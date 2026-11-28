/**
 * @file digaos_hw_adapt.h
 * @brief Pure Zero-Heap Hardware Adaptation Engine Across All SSOT DIGA Models (`89` models / `31` boards / `12` SoCs).
 *
 * HARDWARE-INTEROPERABILITY PROTOTYPE -- NOT LEGALLY CLEAN-ROOM.
 *
 * @standard ISO/IEC 9899:2011 (C11)
 */

#ifndef PANADIGA_DIGAOS_HW_ADAPT_H
#define PANADIGA_DIGAOS_HW_ADAPT_H

#include "generated/digaos_ssot.h"

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/** Video encoder I2C / GPIO control strategy derived from probed board & SSOT model. */
typedef enum digaos_video_encoder_strategy {
    DIGAOS_VIDEO_STRAT_UNKNOWN = 0,
    DIGAOS_VIDEO_STRAT_BH7629_BR_NA = 1,
    DIGAOS_VIDEO_STRAT_C1AB2379_EC = 2,
    DIGAOS_VIDEO_STRAT_DIRECT_DAC = 3
} digaos_video_encoder_strategy_t;

/** Safe read-only NOR BGO/EEMUL aperture resolved for the active target flash layout. */
typedef struct digaos_bgo_aperture {
    bool supported;
    uint32_t bgo_uncached_base_va;
    uint16_t sector_count;
    uint32_t sector_bytes;
    uint16_t first_physical_sa;
    uint32_t eemul_uncached_base_va;
    bool has_sa11_norfrom;
    bool xip_main_guard;
} digaos_bgo_aperture_t;

/** Optional runtime probe hints used to adapt `DigaOS` to the attached DIGA hardware. */
typedef struct digaos_hw_probe {
    const char *model_id;
    uint32_t flash_size_bytes;
    uint8_t ic3001_addr8;
    const char *loader_ver_str;
} digaos_hw_probe_t;

/** Resolved deterministic hardware adaptation plan derived solely from SSOT tables & safe probes. */
typedef struct digaos_hw_plan {
    const digaos_model_entry_t *model;
    const digaos_board_entry_t *board;
    const digaos_train_entry_t *train;
    const digaos_nor_layout_entry_t *nor_layout;
    const char *soc_core_id;
    bool allow_am34_mmio;
    bool lethal_mmio_guard;
    uint32_t ipl_ro_end_off;
    digaos_bgo_aperture_t bgo;
    digaos_video_encoder_strategy_t video_strategy;
    const char *adaptation_reason;
} digaos_hw_plan_t;

/** Find a DIGA model entry case-insensitively by exact ID or prefix/alias (e.g. `DMR-EH55LB-S` -> `DMR-EH55`). */
const digaos_model_entry_t *digaos_find_model(const char *query);

/** Pure fail-closed hardware adaptation resolver across all `DIGAOS_SSOT_MODEL_COUNT` (`89`) DIGA targets. */
bool digaos_resolve_hw_adaptation(const digaos_hw_probe_t *probe, digaos_hw_plan_t *out);

/** Returns the active hardware-adaptation plan (starts fail-closed until digaos_adapt_set_active_model is called). */
const digaos_hw_plan_t *digaos_adapt_active_plan(void);

/** Switches the active hardware-adaptation plan to the matched DIGA model and optional probes. */
bool digaos_adapt_set_active_model(
    const char *model_query,
    uint32_t flash_size_bytes,
    uint8_t ic3001_addr8
);

#ifdef __cplusplus
}
#endif

#endif /* PANADIGA_DIGAOS_HW_ADAPT_H */
