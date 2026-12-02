/**
 * @file picofw_bus_tx_guard_internal.h
 * @brief Internal collaborator header between `picofw_bus_tx_guard.c` and `picofw_bus_rsp_guard.c`.
 *
 * @standard ISO/IEC 9899:2011 (C11)
 */

#ifndef PICOFW_BUS_TX_GUARD_INTERNAL_H
#define PICOFW_BUS_TX_GUARD_INTERNAL_H

#include "flash/picofw_bus_policy.h"

#ifdef __cplusplus
extern "C" {
#endif

/** Validates embedded `$m`/`$x`/`$M`/`$X`/`vFlash*` RSP frames inside UART/BRIDGE TX buffers. */
bool picofw_bus_check_rsp_packets(
    const uint8_t *payload,
    size_t len,
    picofw_bus_deny_t *out_reason
);

#ifdef __cplusplus
}
#endif

#endif /* PICOFW_BUS_TX_GUARD_INTERNAL_H */
