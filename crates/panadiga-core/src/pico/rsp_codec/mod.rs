//! Pure functional GDB Remote Serial Protocol (RSP) frame codec and AM34 read-only safety guards.
//!
//! Shared SSOT across CLI, Tauri bridge, and Python bench tooling for `$<payload>#<xx>` framing,
//! binary `$x` escaping, E05 IPL NOR write protection (`0x80000000..0x807EFFFF` / `0x84..`),
//! `$m`/`$g` response validation, and 28-word (`0x70`-byte) MN103S register decoding.

mod decode;
mod encode;
pub mod policy;
mod stream_filter;

#[cfg(test)]
mod policy_tests;
#[cfg(test)]
mod tests;

pub use decode::{
    G_REGISTER_BYTES, ParsedRspFrame, RspCodecError, check_rsp_e0x_error,
    decode_mn103s_g_registers, decode_rsp_hex_memory, parse_rsp_reply, validate_dump_range,
};
pub use encode::{
    MAX_M_CHUNK, MAX_X_CHUNK, build_nor_lock_frame, build_nor_unlock_frame, build_rsp_frame,
    build_rsp_write_frame, build_rsp_write_frame_with_policy, rsp_checksum,
};
pub use policy::{
    CRITICAL_IPL_BOOT_RANGES, HostRspStreamFilterResult, IPL_READONLY_RANGES, MAX_RSP_ACCUM_BYTES,
    NorWritePolicy, build_am34_gdb_memory_map_xml, build_am34_gdb_memory_map_xml_for_flash,
    filter_host_rsp_packet, filter_host_rsp_packet_for_flash, filter_host_rsp_tcp_stream,
    filter_host_rsp_tcp_stream_for_flash, find_unescaped_rsp_hash, is_am34_lethal_mmio_address,
    is_critical_ipl_boot_address, is_cs0_alias_mirror_for_flash, is_ipl_readonly_address,
    is_nor_write_blocked_for_flash, is_nor_write_blocked_with_policy, nor_nvram_offset_for_flash,
    normalize_flash_bytes, parse_loopback_socket_addr, verify_rsp_frame_checksum,
};
