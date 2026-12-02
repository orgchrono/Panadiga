//! Pure Matsushita Kaseikyo 48-bit wire-frame encoder & Flipper `.ir` decoder shared with `panadiga-ir` and `panadiga-crypto`.

/// Decodes Flipper Zero `.ir` Kaseikyo fields into the wire command byte (`byte 4`).
///
/// Matches `Flipper-IRDB/DVD_Players/Panasonic/Panasonic_DVD_TV.ir` (`address: <dev> 02 20 <hi>`,
/// `command: <c0> <c1> 00 00`) using `((hi & 0x03) << 6) | ((c1 & 0x0F) << 4) | (c0 >> 4)`.
#[must_use]
pub const fn decode_flipper_kaseikyo_command(addr_hi: u8, cmd0: u8, cmd1: u8) -> u8 {
    ((addr_hi & 0x03) << 6) | ((cmd1 & 0x0F) << 4) | (cmd0 >> 4)
}

/// Decodes a Flipper Kaseikyo parsed signal into the 6-byte LSB-first wire frame
/// (`[0x02, 0x20, device, subdevice, cmd_byte, device ^ subdevice ^ cmd_byte]`).
#[must_use]
pub const fn build_kaseikyo_wire_frame(device: u8, subdevice: u8, command: u8) -> [u8; 6] {
    [
        0x02,
        0x20,
        device,
        subdevice,
        command,
        device ^ subdevice ^ command,
    ]
}
