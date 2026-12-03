//! Shared low-level binary & fixed-width ASCII codec helpers for Panasonic firmware containers.

use crate::constants::CIPHER_BLOCK_SIZE;

pub fn read_u16_le(slice: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([slice[off], slice[off + 1]])
}

pub fn read_u32_le(slice: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([slice[off], slice[off + 1], slice[off + 2], slice[off + 3]])
}

pub fn read_u32_be(slice: &[u8], off: usize) -> u32 {
    u32::from_be_bytes([slice[off], slice[off + 1], slice[off + 2], slice[off + 3]])
}

pub fn extract_c_ascii(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

pub fn write_padded_ascii(dst: &mut [u8], text: &str, pad: u8) {
    dst.fill(pad);
    let src = text.as_bytes();
    let count = src.len().min(dst.len());
    dst[..count].copy_from_slice(&src[..count]);
}

pub fn write_toc_entry_list_sum(entry: &mut [u8]) -> u16 {
    let sum_off = entry.len() - 2;
    let list_sum = entry[..sum_off]
        .iter()
        .fold(0u16, |acc, &b| acc.wrapping_add(u16::from(b)));
    entry[sum_off..].copy_from_slice(&list_sum.to_le_bytes());
    list_sum
}

/// Computes the 32-bit unsigned byte-sum checksum (`fvu_checksum_u32`) of a firmware module payload.
#[must_use]
pub fn compute_fvu_byte_sum(bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .fold(0u32, |acc, &b| acc.wrapping_add(u32::from(b)))
}

pub(crate) fn pad_to_block(buf: &mut Vec<u8>) {
    let rem = buf.len() % CIPHER_BLOCK_SIZE;
    if rem != 0 {
        buf.resize(buf.len() + (CIPHER_BLOCK_SIZE - rem), 0);
    }
}

/// Parses either `0x`/`0X`-prefixed hexadecimal or decimal integer strings into a `u32`.
pub fn parse_u32_radix(raw: &str) -> anyhow::Result<u32> {
    use anyhow::Context;
    let trimmed = raw.trim();
    if let Some(hex_body) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        return u32::from_str_radix(hex_body, 16)
            .with_context(|| format!("Invalid hex u32 literal: {raw}"));
    }
    trimmed
        .parse::<u32>()
        .with_context(|| format!("Invalid decimal u32 literal: {raw}"))
}

/// Decoded auxiliary `STB` DVB firmware payload (`CRC:` 256-byte ASCII header + optional zlib stream).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedStbSlot {
    pub bytes: Vec<u8>,
    pub model: Option<String>,
    pub is_zlib: bool,
}

/// Unpacks an `STB` payload beginning with `CRC:` (extracting `Model:` metadata and decompressing `zlib:` streams).
pub fn try_decode_stb_slot(slot_buf: &[u8]) -> Option<DecodedStbSlot> {
    use std::io::Read;

    use flate2::read::ZlibDecoder;

    if slot_buf.len() <= 264 || !slot_buf.starts_with(b"CRC:") {
        return None;
    }
    let hdr_txt = String::from_utf8_lossy(&slot_buf[..256]);
    let model = hdr_txt
        .split('\0')
        .find(|s| s.starts_with("Model:"))
        .map(|s| s.trim_start_matches("Model:").trim().to_string());
    let payload = &slot_buf[256..];
    const MAX_STB_DECODED_BYTES: usize = 16 * 1024 * 1024;
    if hdr_txt.contains("zlib:") && payload.starts_with(&[0x78]) {
        let mut decoder = ZlibDecoder::new(payload).take((MAX_STB_DECODED_BYTES + 1) as u64);
        let mut out = Vec::new();
        decoder.read_to_end(&mut out).ok()?;
        if out.is_empty() || out.len() > MAX_STB_DECODED_BYTES {
            return None;
        }
        return Some(DecodedStbSlot {
            bytes: out,
            model,
            is_zlib: true,
        });
    }
    Some(DecodedStbSlot {
        bytes: payload.to_vec(),
        model,
        is_zlib: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn try_decode_stb_slot_rejects_oversized_zlib_bomb() {
        use flate2::{Compression, write::ZlibEncoder};
        use std::io::Write;

        let mut enc = ZlibEncoder::new(Vec::new(), Compression::best());
        enc.write_all(&vec![0u8; 16 * 1024 * 1024 + 65_536])
            .unwrap();
        let compressed = enc.finish().unwrap();

        let mut slot = vec![0u8; 256];
        let hdr = b"CRC:00000000 Model:EH55 zlib:1";
        slot[..hdr.len()].copy_from_slice(hdr);
        slot.extend_from_slice(&compressed);

        assert!(try_decode_stb_slot(&slot).is_none());
    }
}
