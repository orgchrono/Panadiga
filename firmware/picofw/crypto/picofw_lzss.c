/**
 * @file picofw_lzss.c
 * @brief Pure ISO C11 zero-malloc Panasonic Okumura LZSS sliding-window decompressor.
 *
 * @standard ISO/IEC 9899:2011 (C11)
 */

#include "crypto/picofw_decomp.h"
#include "generated/picofw_ssot.h"

#include <string.h>

size_t picofw_lzss_win_init(uint8_t win4k[4096]) {
    memset(win4k, 0, PICOFW_SSOT_LZSS_WINDOW_SIZE);
    return PICOFW_SSOT_LZSS_WINDOW_INIT;
}

bool picofw_lzss_decompress(
    const uint8_t *src,
    size_t src_len,
    uint8_t *dst,
    size_t dst_cap,
    size_t *out_len,
    uint8_t win4k[4096]
) {
    if ((src == NULL) || (dst == NULL) || (out_len == NULL) || (win4k == NULL)) {
        return false;
    }
    const size_t win_mask = PICOFW_SSOT_LZSS_WINDOW_SIZE - 1u;
    size_t win_pos = picofw_lzss_win_init(win4k);

    size_t src_i = 0u;
    size_t dst_i = 0u;
    uint16_t flags = 0u;

    while (src_i < src_len) {
        flags >>= 1u;
        if ((flags & 0x100u) == 0u) {
            if (src_i >= src_len) {
                break;
            }
            flags = (uint16_t)src[src_i++] | 0xFF00u;
        }
        if ((flags & 1u) == 0u) {
            if ((src_i + 1u) >= src_len) {
                break;
            }
            const uint8_t b1 = src[src_i++];
            const uint8_t b2 = src[src_i++];
            size_t off = (size_t)b1 | (((size_t)(b2 & 0xF0u)) << 4u);
            const size_t match_len = ((size_t)(b2 & 0x0Fu)) + 3u;
            for (size_t k = 0u; k < match_len; ++k) {
                if (dst_i >= dst_cap) {
                    return false;
                }
                const uint8_t c = win4k[off];
                dst[dst_i++] = c;
                win4k[win_pos] = c;
                win_pos = (win_pos + 1u) & win_mask;
                off = (off + 1u) & win_mask;
            }
        } else {
            if (src_i >= src_len) {
                break;
            }
            if (dst_i >= dst_cap) {
                return false;
            }
            const uint8_t c = src[src_i++];
            dst[dst_i++] = c;
            win4k[win_pos] = c;
            win_pos = (win_pos + 1u) & win_mask;
        }
    }
    *out_len = dst_i;
    return true;
}
