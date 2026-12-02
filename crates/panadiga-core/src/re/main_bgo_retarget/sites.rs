use super::BytePatchSite;
use super::tables::va_off;

pub(super) use super::sites_slices::NFD_4MB_TO_8MB_SLICE_SITES;

const fn byte_site(va: u32, expect: u8, replace: u8) -> BytePatchSite {
    BytePatchSite {
        offset: va_off(va),
        expect,
        replace,
    }
}

pub(super) const NFD_4MB_TO_8MB_BYTE_SITES: &[BytePatchSite] = &[
    // NFD control clear size & file-slot struct offsets (`0x1CC4/0x1CC0/0x1C00 -> 0x26C4/0x26C0/0x2600`).
    BytePatchSite {
        offset: va_off(0x574A_8812),
        expect: 0x1C,
        replace: 0x26,
    },
    BytePatchSite {
        offset: va_off(0x574A_A18C),
        expect: 0x1C,
        replace: 0x26,
    },
    BytePatchSite {
        offset: va_off(0x574A_A28E),
        expect: 0x1C,
        replace: 0x26,
    },
    BytePatchSite {
        offset: va_off(0x574A_A2B6),
        expect: 0x1C,
        replace: 0x26,
    },
    // Page-map block count `0x09 -> 0x0E`.
    BytePatchSite {
        offset: va_off(0x574A_888C),
        expect: 0x09,
        replace: 0x0E,
    },
    BytePatchSite {
        offset: va_off(0x574A_88AB),
        expect: 0x09,
        replace: 0x0E,
    },
    BytePatchSite {
        offset: va_off(0x574A_89D3),
        expect: 0x09,
        replace: 0x0E,
    },
    BytePatchSite {
        offset: va_off(0x574A_8A36),
        expect: 0x09,
        replace: 0x0E,
    },
    BytePatchSite {
        offset: va_off(0x574A_8E7D),
        expect: 0x09,
        replace: 0x0E,
    },
    BytePatchSite {
        offset: va_off(0x574A_8EE0),
        expect: 0x09,
        replace: 0x0E,
    },
    BytePatchSite {
        offset: va_off(0x574A_9B05),
        expect: 0x09,
        replace: 0x0E,
    },
    BytePatchSite {
        offset: va_off(0x574A_A75D),
        expect: 0x09,
        replace: 0x0E,
    },
    // Directory ID ceiling `0x0A1A -> 0x0F24`.
    BytePatchSite {
        offset: va_off(0x574A_866D),
        expect: 0x1A,
        replace: 0x24,
    },
    BytePatchSite {
        offset: va_off(0x574A_866E),
        expect: 0x0A,
        replace: 0x0F,
    },
    // Backup page-map DID `0x0A11 -> 0x0F16`.
    BytePatchSite {
        offset: va_off(0x574A_8893),
        expect: 0x11,
        replace: 0x16,
    },
    BytePatchSite {
        offset: va_off(0x574A_8894),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_895A),
        expect: 0x11,
        replace: 0x16,
    },
    BytePatchSite {
        offset: va_off(0x574A_895B),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_8987),
        expect: 0x11,
        replace: 0x16,
    },
    BytePatchSite {
        offset: va_off(0x574A_8988),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_9034),
        expect: 0x11,
        replace: 0x16,
    },
    BytePatchSite {
        offset: va_off(0x574A_9035),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_9F00),
        expect: 0x11,
        replace: 0x16,
    },
    BytePatchSite {
        offset: va_off(0x574A_9F01),
        expect: 0x0A,
        replace: 0x0F,
    },
    // Primary DID bases (`0x0A01/0x0A02/0x0A07 -> 0x0F01/0x0F02/0x0F07`).
    BytePatchSite {
        offset: va_off(0x574A_884D),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_8875),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_88B0),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_88B8),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_88DB),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_894E),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_8960),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_8983),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_8A44),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_8A98),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_8B24),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_8B2C),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_8B5D),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_8F46),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_8FD0),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_90A6),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_A1A1),
        expect: 0x0A,
        replace: 0x0F,
    },
    // NFD free-page budget / scan ceilings (`0x0A00 -> 0x0F00`).
    BytePatchSite {
        offset: va_off(0x574A_6B84),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_8E4E),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_9ACA),
        expect: 0x0A,
        replace: 0x0F,
    },
    BytePatchSite {
        offset: va_off(0x574A_A52C),
        expect: 0x0A,
        replace: 0x0F,
    },
    // BGO sector scan limits (`39 -> 45` physical sectors in `0x574AECBB`/`0x574AF6A3`/`0x574AF72B`/`0x574AF7CC`/`0x574AF8AE`).
    BytePatchSite {
        offset: va_off(0x574A_ECC4),
        expect: 0x27,
        replace: 0x2D,
    },
    BytePatchSite {
        offset: va_off(0x574A_F6AD),
        expect: 0x27,
        replace: 0x2D,
    },
    BytePatchSite {
        offset: va_off(0x574A_F735),
        expect: 0x27,
        replace: 0x2D,
    },
    BytePatchSite {
        offset: va_off(0x574A_F7D6),
        expect: 0x27,
        replace: 0x2D,
    },
    BytePatchSite {
        offset: va_off(0x574A_F9CA),
        expect: 0x27,
        replace: 0x2D,
    },
    // P5 reserve sector count (`8 -> 4` so `P1(1) + P2(40) + P5(4) = 45`, matching native 8 MiB IPL).
    BytePatchSite {
        offset: va_off(0x574A_F32A),
        expect: 0x08,
        replace: 0x04,
    },
    // S13A (`FUN_4401f8fc`, `0x574A_FBB8..=FBBA`): NOP `mov 0x2000, a3` so P1 spare alloc keeps `a3 = 0x10000`.
    byte_site(0x574A_FBB8, 0x27, 0xCB),
    byte_site(0x574A_FBB9, 0x00, 0xCB),
    byte_site(0x574A_FBBA, 0x20, 0xCB),
    // S13B (`FUN_4401f8fc`, `0x574A_FC18`): P5 reserve pop count `8 -> 4` (prevents shifting 0x0000 into P5[3]).
    byte_site(0x574A_FC18, 0x08, 0x04),
    // Retarget `blt` at `0x574B_2410` so `add -1, d0` branch lands on trampoline S6B (`0x574B_242B`).
    BytePatchSite {
        offset: va_off(0x574B_2411),
        expect: 0x1A,
        replace: 0x1B,
    },
    // Cross-page_map `struct nfd_ctrl` relative displacements (`±0x0A00` shift from `page_map` `0x1400 -> 0x1E00`).
    // 28 sites: `file_slot_tbl -> omap_a` (`-0x1A00 + {0,8,12}` -> `-0x2400 + {0,8,12}`)
    byte_site(0x574A_6B21, 0xE6, 0xDC),
    byte_site(0x574A_6C94, 0xE6, 0xDC),
    byte_site(0x574A_6C9B, 0xE6, 0xDC),
    byte_site(0x574A_7094, 0xE6, 0xDC),
    byte_site(0x574A_709A, 0xE6, 0xDC),
    byte_site(0x574A_79CA, 0xE6, 0xDC),
    byte_site(0x574A_79D6, 0xE6, 0xDC),
    byte_site(0x574A_7B68, 0xE6, 0xDC),
    byte_site(0x574A_7E95, 0xE6, 0xDC),
    byte_site(0x574A_7E9B, 0xE6, 0xDC),
    byte_site(0x574A_81BE, 0xE6, 0xDC),
    byte_site(0x574A_81C3, 0xE6, 0xDC),
    byte_site(0x574A_83AD, 0xE6, 0xDC),
    byte_site(0x574A_83B3, 0xE6, 0xDC),
    byte_site(0x574A_8FB1, 0xE6, 0xDC),
    byte_site(0x574A_9088, 0xE6, 0xDC),
    byte_site(0x574A_9384, 0xE6, 0xDC),
    byte_site(0x574A_9390, 0xE6, 0xDC),
    byte_site(0x574A_93EE, 0xE6, 0xDC),
    byte_site(0x574A_93F3, 0xE6, 0xDC),
    byte_site(0x574A_9468, 0xE6, 0xDC),
    byte_site(0x574A_947D, 0xE6, 0xDC),
    byte_site(0x574A_9720, 0xE6, 0xDC),
    byte_site(0x574A_97C7, 0xE6, 0xDC),
    byte_site(0x574A_993E, 0xE6, 0xDC),
    byte_site(0x574A_99E6, 0xE6, 0xDC),
    byte_site(0x574A_A5B1, 0xE6, 0xDC),
    byte_site(0x574A_A605, 0xE6, 0xDC),
    // 4 sites: `file_slot_tbl -> omap_b` (`-0x1900 + {0,8}` -> `-0x2300 + {0,8}`)
    byte_site(0x574A_8FA7, 0xE7, 0xDD),
    byte_site(0x574A_9075, 0xE7, 0xDD),
    byte_site(0x574A_A658, 0xE7, 0xDD),
    byte_site(0x574A_A6A5, 0xE7, 0xDD),
    // 7 sites: `file_slot_tbl -> hdr` (`-0x1C00 + {0,4,8}` -> `-0x2600 + {0,4,8}`)
    byte_site(0x574A_9287, 0xE4, 0xDA),
    byte_site(0x574A_94EC, 0xE4, 0xDA),
    byte_site(0x574A_9A05, 0xE4, 0xDA),
    byte_site(0x574A_9A0B, 0xE4, 0xDA),
    byte_site(0x574A_A0C0, 0xE4, 0xDA),
    byte_site(0x574A_A5B9, 0xE4, 0xDA),
    byte_site(0x574A_A65F, 0xE4, 0xDA),
    // 3 sites: `file_slot_tbl -> page_map` (`-0x1400 -> -0x1E00`)
    byte_site(0x574A_70ED, 0xEC, 0xE2),
    byte_site(0x574A_939C, 0xEC, 0xE2),
    byte_site(0x574A_9758, 0xEC, 0xE2),
    // 2 sites: `omap_a -> file_slot_tbl/next_entry` (`+0x1A02/+0x1AC2 -> +0x2402/+0x24C2`)
    byte_site(0x574A_A370, 0x1A, 0x24),
    byte_site(0x574A_A389, 0x1A, 0x24),
    // 4 sites: `hdr+8 -> file_slot_tbl` (`+0x1BF8/+0x1BFA -> +0x25F8/+0x25FA`)
    byte_site(0x574A_92B2, 0x1B, 0x25),
    byte_site(0x574A_92B9, 0x1B, 0x25),
    byte_site(0x574A_A0EA, 0x1B, 0x25),
    byte_site(0x574A_A0F1, 0x1B, 0x25),
];
