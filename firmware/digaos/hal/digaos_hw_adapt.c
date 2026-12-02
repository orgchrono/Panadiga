/**
 * @file digaos_hw_adapt.c
 * @brief Pure Zero-Heap Multi-Model DIGA Hardware Adaptation Resolver.
 *
 * HARDWARE-INTEROPERABILITY PROTOTYPE -- NOT LEGALLY CLEAN-ROOM.
 *
 * Enforces 4 MiB vs 8 MiB BGO geometry guards, XIP `MAIN_XIP` exclusion (`DMR-ES35V`),
 * permanent >= 256 KiB `IPL_RO_E05` bounds, lethal MMIO locks, and `UNVERIFIED_MMIO`
 * isolation on non-AM34 SoCs (`SPARC v8 DoMiNo`, `UniPhier ARMv7/ARMv8`, `AM33-2`).
 *
 * @standard ISO/IEC 9899:2011 (C11)
 */

#include "hal/digaos_hw_adapt.h"
#include "hal/am34_mmio.h"
#include "hal/digaos_soc_stubs.h"

#include <string.h>

static char to_ascii_upper(char ch) {
    if ((ch >= 'a') && (ch <= 'z')) {
        return (char)(ch - ('a' - 'A'));
    }
    return ch;
}

static bool ascii_ieq(const char *a, const char *b) {
    if ((a == NULL) || (b == NULL)) {
        return false;
    }
    while ((*a != '\0') && (*b != '\0')) {
        if (to_ascii_upper(*a) != to_ascii_upper(*b)) {
            return false;
        }
        ++a;
        ++b;
    }
    return (*a == '\0') && (*b == '\0');
}

static bool ascii_starts_with_ci(const char *haystack, const char *prefix) {
    if ((haystack == NULL) || (prefix == NULL)) {
        return false;
    }
    while (*prefix != '\0') {
        if (to_ascii_upper(*haystack) != to_ascii_upper(*prefix)) {
            return false;
        }
        ++haystack;
        ++prefix;
    }
    return true;
}

static const digaos_soc_entry_t *find_soc_by_id(const char *soc_id) {
    if ((soc_id == NULL) || (*soc_id == '\0')) {
        return NULL;
    }
    for (size_t i = 0u; i < DIGAOS_SSOT_SOC_COUNT; ++i) {
        if (strcmp(k_digaos_ssot_socs[i].id, soc_id) == 0) {
            return &k_digaos_ssot_socs[i];
        }
    }
    return NULL;
}

static const digaos_nor_layout_entry_t *find_nor_layout_by_id(const char *layout_id) {
    if ((layout_id == NULL) || (*layout_id == '\0')) {
        return NULL;
    }
    for (size_t i = 0u; i < DIGAOS_SSOT_NOR_LAYOUT_COUNT; ++i) {
        if (strcmp(k_digaos_ssot_nor_layouts[i].id, layout_id) == 0) {
            return &k_digaos_ssot_nor_layouts[i];
        }
    }
    return NULL;
}

const digaos_model_entry_t *digaos_find_model(const char *query) {
    if ((query == NULL) || (*query == '\0')) {
        return NULL;
    }
    while (*query == ' ') {
        ++query;
    }
    if (*query == '\0') {
        return NULL;
    }

    char norm[48];
    const bool has_dmr = ascii_starts_with_ci(query, "DMR-");
    size_t w = 0u;
    if (!has_dmr) {
        static const char k_pfx[] = "DMR-";
        for (size_t i = 0u; i < 4u; ++i) {
            norm[w++] = k_pfx[i];
        }
    }
    while ((*query != '\0') && (*query != ' ') && ((w + 1u) < sizeof(norm))) {
        norm[w++] = *query++;
    }
    norm[w] = '\0';

    /* 1. Exact case-insensitive match has highest precedence. */
    for (size_t i = 0u; i < DIGAOS_SSOT_MODEL_COUNT; ++i) {
        if (ascii_ieq(norm, k_digaos_ssot_models[i].model_id)) {
            return &k_digaos_ssot_models[i];
        }
    }

    /* 2. Longest regional/alias prefix match (e.g. DMR-EH55LB-S -> DMR-EH55, without truncating numbers). */
    const digaos_model_entry_t *best = NULL;
    size_t best_len = 0u;
    for (size_t i = 0u; i < DIGAOS_SSOT_MODEL_COUNT; ++i) {
        const char *mid = k_digaos_ssot_models[i].model_id;
        const size_t mlen = strlen(mid);
        if ((mlen < w) && (mlen > best_len) && ascii_starts_with_ci(norm, mid)) {
            const char next = norm[mlen];
            const bool boundary_ok = (next < '0') || (next > '9');
            if (boundary_ok) {
                best = &k_digaos_ssot_models[i];
                best_len = mlen;
            }
        }
    }
    return best;
}

static uint16_t spansion_8mb_bottom_sa_from_off(uint32_t byte_off) {
    /* Spansion S29JL064H: bottom 64 KiB is 8x8 KiB (SA0..SA7), followed by 64 KiB SA8..SA133. */
    if (byte_off < DIGAOS_SSOT_BGO_SECTOR_BYTES) {
        return (uint16_t)(byte_off >> 13);
    }
    return (uint16_t)(7u + (uint16_t)(byte_off >> 16));
}

static void populate_am34_bgo_aperture(
    const digaos_hw_probe_t *probe,
    const digaos_train_entry_t *train,
    const digaos_nor_layout_entry_t *nor_layout,
    digaos_bgo_aperture_t *bgo,
    const char **out_reason
) {
    memset(bgo, 0, sizeof(*bgo));
    bgo->sector_bytes = DIGAOS_SSOT_BGO_SECTOR_BYTES;
    const digaos_nor_layout_entry_t *const layout_4m =
        find_nor_layout_by_id("loader_ver063_4mb_top_bgo35");
    const digaos_nor_layout_entry_t *const layout_8m =
        find_nor_layout_by_id("eh55_ver061_on_s29jl064h");

    /* Preserve no-BGO or XIP MAIN partitions before checking 4 MiB flash override (anti-XIP trap). */
    if (nor_layout != NULL) {
        if (nor_layout->bgo_sector_count == 0u) {
            bgo->supported = false;
            *out_reason = "AM34_NOR_LAYOUT_NO_BGO";
            return;
        }
        bgo->xip_main_guard = (nor_layout->has_main_xip != 0u);
    }

    /* Probed 4 MiB flash physically overrides any 8 MiB assumption (anti-4MB/8MB trap) when not XIP-locked. */
    if (!bgo->xip_main_guard && (layout_4m != NULL) && (probe->flash_size_bytes == layout_4m->flash_bytes)) {
        bgo->supported = true;
        bgo->bgo_uncached_base_va = AM34_DIGAOS_IPL_CS1_BASE | layout_4m->bgo_start_off;
        bgo->sector_count = layout_4m->bgo_sector_count;
        bgo->first_physical_sa = (uint16_t)(layout_4m->bgo_start_off >> 16);
        bgo->eemul_uncached_base_va = (layout_4m->has_eemul != 0u)
            ? (AM34_DIGAOS_IPL_CS1_BASE | layout_4m->nvram_start_off)
            : 0UL;
        *out_reason = "AM34_PROBED_4MB_TOPBOOT_BGO31";
        return;
    }

    if (nor_layout != NULL) {
        if (nor_layout->bgo_sector_count == 0u) {
            bgo->supported = false;
            *out_reason = "AM34_NOR_LAYOUT_NO_BGO";
            return;
        }
        bgo->supported = true;
        bgo->bgo_uncached_base_va = AM34_DIGAOS_IPL_CS1_BASE | nor_layout->bgo_start_off;
        bgo->sector_count = nor_layout->bgo_sector_count;
        bgo->eemul_uncached_base_va = (nor_layout->has_eemul != 0u)
            ? (AM34_DIGAOS_IPL_CS1_BASE | nor_layout->nvram_start_off)
            : 0UL;
        bgo->xip_main_guard = (nor_layout->has_main_xip != 0u);
        if ((layout_8m != NULL) &&
            (nor_layout->flash_bytes == layout_8m->flash_bytes) &&
            (nor_layout->bgo_start_off >= DIGAOS_SSOT_BGO_SECTOR_BYTES)) {
            bgo->first_physical_sa = spansion_8mb_bottom_sa_from_off(nor_layout->bgo_start_off);
            if (bgo->xip_main_guard) {
                *out_reason = "AM34_8MB_XIP_MAIN_ISOLATED_BGO";
            } else if ((AM34_DIGAOS_IPL_CS1_BASE | nor_layout->bgo_start_off) == DIGAOS_SSOT_BGO_BASE) {
                bgo->has_sa11_norfrom = true;
                *out_reason = "AM34_8MB_S29JL064H_BGO45_SA26";
            } else {
                *out_reason = "AM34_8MB_BOTTOMBOOT_BGO";
            }
            return;
        }
        if ((layout_4m != NULL) && (nor_layout->flash_bytes == layout_4m->flash_bytes)) {
            bgo->first_physical_sa = (uint16_t)(nor_layout->bgo_start_off >> 16);
            *out_reason = "AM34_4MB_TOPBOOT_BGO31";
            return;
        }
        memset(bgo, 0, sizeof(*bgo));
        bgo->sector_bytes = DIGAOS_SSOT_BGO_SECTOR_BYTES;
        bgo->supported = false;
        *out_reason = "AM34_UNVERIFIED_FLASH_GEOMETRY_ISOLATED";
        return;
    }

    if ((train != NULL) && ((train->bgo_flags & 0x01u) != 0u)) {
        bgo->supported = true;
        bgo->bgo_uncached_base_va = train->bgo_uncached_base_va;
        bgo->sector_count = train->bgo_sector_count;
        bgo->first_physical_sa = train->bgo_first_physical_sa;
        bgo->has_sa11_norfrom = ((train->bgo_flags & 0x02u) != 0u);
        bgo->eemul_uncached_base_va = train->eemul_uncached_base_va;
        *out_reason = "AM34_SSOT_TRAIN_BGO";
        return;
    }

    /* Fail closed when neither nor_layout nor SSOT train metadata proves flash BGO aperture. */
    bgo->supported = false;
    *out_reason = "AM34_BGO_UNVERIFIED_FAIL_CLOSED";
}

static digaos_video_encoder_strategy_t resolve_video_strategy(
    const digaos_hw_probe_t *probe,
    const digaos_model_entry_t *model,
    bool allow_am34
) {
    if (!allow_am34) {
        return DIGAOS_VIDEO_STRAT_UNKNOWN;
    }
    if (probe->ic3001_addr8 == AM34_DIGAOS_IC3001_EC_C1AB2379_ADDR8) {
        return DIGAOS_VIDEO_STRAT_C1AB2379_EC;
    }
    if ((probe->ic3001_addr8 == AM34_DIGAOS_IC3001_BR_BH7629_ADDR8_L) ||
        (probe->ic3001_addr8 == AM34_DIGAOS_IC3001_BR_BH7629_ADDR8_H)) {
        return DIGAOS_VIDEO_STRAT_BH7629_BR_NA;
    }
    if ((strstr(model->region_suffix, "LB") != NULL) ||
        (strcmp(model->region_suffix, "P") == 0) ||
        (strstr(model->region_suffix, "P/") != NULL)) {
        return DIGAOS_VIDEO_STRAT_BH7629_BR_NA;
    }
    return DIGAOS_VIDEO_STRAT_C1AB2379_EC;
}

bool digaos_resolve_hw_adaptation(const digaos_hw_probe_t *probe, digaos_hw_plan_t *out) {
    if ((probe == NULL) || (out == NULL) || (probe->model_id == NULL) || (probe->model_id[0] == '\0')) {
        return false;
    }
    memset(out, 0, sizeof(*out));

    const digaos_model_entry_t *model = digaos_find_model(probe->model_id);
    if (model == NULL) {
        return false;
    }

    const digaos_board_entry_t *board =
        (model->board_idx < DIGAOS_SSOT_BOARD_COUNT) ? &k_digaos_ssot_boards[model->board_idx] : NULL;
    const digaos_train_entry_t *train =
        (model->train_idx < DIGAOS_SSOT_TRAIN_COUNT) ? &k_digaos_ssot_trains[model->train_idx] : NULL;
    const digaos_nor_layout_entry_t *nor_layout =
        (model->nor_layout_idx < DIGAOS_SSOT_NOR_LAYOUT_COUNT)
            ? &k_digaos_ssot_nor_layouts[model->nor_layout_idx]
            : NULL;

    const char *soc_core = "";
    if (board != NULL) {
        const digaos_soc_entry_t *soc = find_soc_by_id(board->soc_id);
        if (soc != NULL) {
            soc_core = soc->core_ref;
        }
    }
    if ((*soc_core == '\0') && (train != NULL)) {
        soc_core = train->soc_core_id;
    }

    const digaos_soc_target_t *soc_target = digaos_soc_find_target(soc_core);
    const bool is_am34 = (strcmp(soc_core, "mn10300_am34") == 0);
    const bool soc_exec_ok = (soc_target != NULL) &&
                             (soc_target->mmio_verified != 0u) &&
                             (soc_target->is_primary_executable != 0u);
    const bool allow_am34 = is_am34 && soc_exec_ok && ((train != NULL) || (nor_layout != NULL));
    const uint32_t default_ipl_span = DIGAOS_SSOT_IPL_CS0_END - DIGAOS_SSOT_IPL_CS0_BASE;
    uint32_t ipl_end = default_ipl_span;
    if ((nor_layout != NULL) && (nor_layout->ipl_end_off < 0xFFFFFFFFUL) &&
        ((nor_layout->ipl_end_off + 1UL) > default_ipl_span)) {
        ipl_end = nor_layout->ipl_end_off + 1UL;
    }

    out->model = model;
    out->board = board;
    out->train = train;
    out->nor_layout = nor_layout;
    out->soc_core_id = soc_core;
    out->allow_am34_mmio = allow_am34;
    out->lethal_mmio_guard = true;
    out->ipl_ro_end_off = ipl_end;
    out->video_strategy = resolve_video_strategy(probe, model, allow_am34);

    if (!allow_am34) {
        out->bgo.supported = false;
        out->bgo.sector_bytes = DIGAOS_SSOT_BGO_SECTOR_BYTES;
        out->adaptation_reason = is_am34
            ? "UNVERIFIED_AM34_MISSING_TRAIN_AND_LAYOUT"
            : "UNVERIFIED_NON_AM34_ISOLATED";
        return true;
    }

    const char *reason = "AM34_ADAPTED";
    populate_am34_bgo_aperture(probe, train, nor_layout, &out->bgo, &reason);
    out->adaptation_reason = reason;
    return true;
}

static bool g_hal_adapt_initialized = false;
static digaos_hw_plan_t g_hal_active_plan;

const digaos_hw_plan_t *digaos_adapt_active_plan(void) {
    if (!g_hal_adapt_initialized) {
        memset(&g_hal_active_plan, 0, sizeof(g_hal_active_plan));
        g_hal_active_plan.soc_core_id = "";
        g_hal_active_plan.allow_am34_mmio = false;
        g_hal_active_plan.lethal_mmio_guard = true;
        g_hal_active_plan.ipl_ro_end_off = DIGAOS_SSOT_IPL_CS0_END - DIGAOS_SSOT_IPL_CS0_BASE;
        g_hal_active_plan.bgo.sector_bytes = DIGAOS_SSOT_BGO_SECTOR_BYTES;
        g_hal_active_plan.adaptation_reason = "UNVERIFIED_UNINITIALIZED_FAIL_CLOSED";
        g_hal_adapt_initialized = true;
    }
    return &g_hal_active_plan;
}

bool digaos_adapt_set_active_model(
    const char *model_query,
    uint32_t flash_size_bytes,
    uint8_t ic3001_addr8
) {
    const digaos_hw_probe_t probe = { model_query, flash_size_bytes, ic3001_addr8, NULL };
    digaos_hw_plan_t next;
    if (!digaos_resolve_hw_adaptation(&probe, &next)) {
        return false;
    }
    g_hal_active_plan = next;
    g_hal_adapt_initialized = true;
    return true;
}
