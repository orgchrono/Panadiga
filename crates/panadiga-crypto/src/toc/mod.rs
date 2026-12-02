//! Pure deterministic parser, validator, and formatter for Panasonic `.FRM` TOC tables.
//!
//! Zero filesystem, mmap, or terminal I/O belongs in this module; file loading lives in `toc_io`.

mod layout;
mod parse;
mod report;

#[cfg(test)]
mod tests;

pub use layout::TocLayout;
pub(crate) use parse::parse_decrypted_toc_with_key;
pub use parse::{
    decrypt_and_parse_frm_toc, decrypt_frm_toc_with_detected_key, decrypt_frm_toc_with_keyring,
    interpret_frm_target_flag, parse_sd_frm_toc, parse_sd_frm_toc_with_layout,
    strip_panasonic_outer_header,
};
pub use report::{analyze_frm_toc_report, analyze_toc, format_toc_dump_lines};
