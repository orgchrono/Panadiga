//! `.FRM` TOC metadata retargeting (`PANA_DVD.FRM` Feistel & `PANA__SD.FRM` plaintext).

use anyhow::{Result, bail};

use crate::constants::{
    PANA_FEISTEL_ROUND_KEY_32B, PANA_FEISTEL_SBOX_256, PANA_FRM_TOC_REGION_SIZE,
    PANA_SD_TOC_REGION_SIZE,
};
use crate::crypto::codec::{read_u32_le, write_padded_ascii, write_toc_entry_list_sum};
use crate::crypto::{
    TocLayout, adler32_panasonic_strided, decrypt_frm_toc_with_detected_key,
    feistel_decrypt_buffer, feistel_encrypt_buffer, parse_sd_frm_toc_with_layout,
    strip_panasonic_outer_header,
};
use crate::nvram::calculate_hashes;

use super::types::{FrmRetargetReport, validate_ascii_field};

fn collect_valid_indices(entries: &[crate::crypto::DecryptedFrmTocEntry]) -> Vec<usize> {
    entries
        .iter()
        .filter(|e| e.list_sum_valid && !e.module_name.trim().is_empty() && e.module_size > 0)
        .map(|e| e.index)
        .collect()
}

/// Retargets `.FRM` TOC model/hardware fields cleanly and recalculates `list_sum_u16` (+ Feistel for DVD).
pub fn retarget_frm_toc_bytes(
    bytes: &[u8],
    hw_family: Option<&str>,
    model_group: Option<&str>,
    oem_char: Option<char>,
    target_flag: Option<u8>,
) -> Result<(Vec<u8>, FrmRetargetReport)> {
    if let Some(hw) = hw_family {
        validate_ascii_field("TOC hardware_family", hw, 8)?;
    }
    if let Some(oem) = oem_char
        && !oem.is_ascii_graphic()
    {
        bail!("TOC oem_char must be a printable ASCII character");
    }

    let (toc_slice, has_outer_48b) = strip_panasonic_outer_header(bytes);
    let outer_off = if has_outer_48b { 0x30usize } else { 0usize };
    let outer_toc_enc_flag = if has_outer_48b {
        if adler32_panasonic_strided(&bytes[..44], 1) == read_u32_le(bytes, 44) {
            bytes[43] != 0
        } else {
            true
        }
    } else {
        true
    };

    let dvd_attempt = if outer_toc_enc_flag {
        let (_kname, rk, dvd_l, dvd_entries) = decrypt_frm_toc_with_detected_key(bytes);
        let active = collect_valid_indices(&dvd_entries);
        (!active.is_empty()).then_some((dvd_l, active, rk))
    } else {
        None
    };

    let (layout, active_indices, is_dvd, detected_key) = if let Some((dvd_l, active, rk)) =
        dvd_attempt
    {
        (dvd_l, active, true, rk)
    } else {
        let (sd_layout, sd_entries) = parse_sd_frm_toc_with_layout(toc_slice);
        let active = collect_valid_indices(&sd_entries);
        if let Some(l) = sd_layout
            && !active.is_empty()
        {
            (l, active, false, PANA_FEISTEL_ROUND_KEY_32B)
        } else {
            bail!(
                "Unrecognized .FRM container (neither valid plaintext SD TOC nor Feistel DVD TOC)"
            );
        }
    };

    let max_grp = if layout == TocLayout::Sd64B { 12 } else { 6 };
    if let Some(grp) = model_group {
        validate_ascii_field("TOC model_group", grp, max_grp)?;
    }

    let stride = layout.stride_bytes();
    let max_idx_end = (active_indices.iter().copied().max().unwrap_or(0) + 1) * stride;
    let toc_span = if is_dvd {
        let target_region = if layout == TocLayout::Dvd64B || max_idx_end > PANA_FRM_TOC_REGION_SIZE
        {
            PANA_SD_TOC_REGION_SIZE
        } else {
            PANA_FRM_TOC_REGION_SIZE
        };
        target_region.min(toc_slice.len() & !7)
    } else {
        PANA_SD_TOC_REGION_SIZE.min(toc_slice.len())
    };
    if toc_span < max_idx_end {
        bail!(
            "Container TOC span (0x{toc_span:X} B) smaller than required slot bound (0x{max_idx_end:X} B) for {}",
            layout.label()
        );
    }

    let mut out = bytes.to_vec();
    let toc_buf = &mut out[outer_off..outer_off + toc_span];
    if is_dvd {
        feistel_decrypt_buffer(toc_buf, &detected_key, &PANA_FEISTEL_SBOX_256);
    }

    for &idx in &active_indices {
        let entry = &mut toc_buf[idx * stride..(idx + 1) * stride];
        let uses_adler32 = entry.len() == 48
            && adler32_panasonic_strided(&entry[..0x2C], 1) == read_u32_le(entry, 0x2C);
        if let Some(hw) = hw_family {
            write_padded_ascii(&mut entry[0x10..0x18], hw.trim(), 0);
        }
        match layout {
            TocLayout::Sd64B => {
                if let Some(flag) = target_flag {
                    entry[0x18] = flag;
                }
                if let Some(grp) = model_group {
                    write_padded_ascii(&mut entry[0x30..0x3C], grp.trim(), 0);
                }
            }
            TocLayout::Sd48B => {
                // `Loader ver0.61` `sd_find_firm_entry` matches `[0x18] == model_prefix` (e.g. `'M'`) and `[0x19] == target_flag`.
                if let Some(oem) = oem_char {
                    entry[0x18] = oem as u8;
                }
                if let Some(flag) = target_flag {
                    if flag.is_ascii_alphabetic() {
                        entry[0x18] = flag;
                    } else {
                        entry[0x19] = flag;
                    }
                }
                if let Some(grp) = model_group {
                    write_padded_ascii(&mut entry[0x1A..0x20], grp.trim(), 0);
                }
            }
            TocLayout::Dvd48B | TocLayout::Dvd64B => {
                if let Some(oem) = oem_char {
                    entry[0x18] = oem as u8;
                }
                if let Some(flag) = target_flag {
                    entry[0x19] = flag;
                }
                if let Some(grp) = model_group {
                    write_padded_ascii(&mut entry[0x1A..0x20], grp.trim(), 0);
                }
            }
        }
        if uses_adler32 {
            let hdr_sum = adler32_panasonic_strided(&entry[..0x2C], 1);
            entry[0x2C..0x30].copy_from_slice(&hdr_sum.to_le_bytes());
        } else {
            write_toc_entry_list_sum(entry);
        }
    }

    if is_dvd {
        feistel_encrypt_buffer(
            &mut out[outer_off..outer_off + toc_span],
            &detected_key,
            &PANA_FEISTEL_SBOX_256,
        );
    }

    let final_entries = if is_dvd {
        decrypt_frm_toc_with_detected_key(&out).3
    } else {
        parse_sd_frm_toc_with_layout(&out[outer_off..]).1
    };
    let (_, sha256) = calculate_hashes(&out);
    Ok((
        out,
        FrmRetargetReport {
            layout: layout.label().to_string(),
            total_bytes: bytes.len(),
            updated_entries: active_indices.len(),
            entries: final_entries,
            sha256,
        },
    ))
}
