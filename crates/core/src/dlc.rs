//! Conversion between a DLC (0–15) and a payload length in bytes.

/// Payload length for each DLC value, as defined by ISO 11898-1 (CAN FD).
const DLC_TO_LEN: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 12, 16, 20, 24, 32, 48, 64];

/// Payload length encoded by `dlc`, or `None` if `dlc` is above 15.
#[must_use]
pub fn dlc_to_len(dlc: u8) -> Option<u8> {
    DLC_TO_LEN.get(usize::from(dlc)).copied()
}

/// DLC encoding exactly `len` bytes, or `None` if no DLC encodes that length.
#[must_use]
pub fn len_to_dlc(len: u8) -> Option<u8> {
    DLC_TO_LEN
        .iter()
        .position(|&l| l == len)
        .and_then(|index| u8::try_from(index).ok())
}
