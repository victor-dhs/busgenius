//! Tests for the DLC / payload length conversion.

use busgenius_core::{dlc_to_len, len_to_dlc};

const TABLE: [(u8, u8); 16] = [
    (0, 0),
    (1, 1),
    (2, 2),
    (3, 3),
    (4, 4),
    (5, 5),
    (6, 6),
    (7, 7),
    (8, 8),
    (9, 12),
    (10, 16),
    (11, 20),
    (12, 24),
    (13, 32),
    (14, 48),
    (15, 64),
];

#[test]
fn every_dlc_maps_to_its_length() {
    for (dlc, len) in TABLE {
        assert_eq!(dlc_to_len(dlc), Some(len), "dlc {dlc}");
    }
}

#[test]
fn every_valid_length_maps_back_to_its_dlc() {
    for (dlc, len) in TABLE {
        assert_eq!(len_to_dlc(len), Some(dlc), "len {len}");
    }
}

#[test]
fn dlc_above_15_is_invalid() {
    assert_eq!(dlc_to_len(16), None);
    assert_eq!(dlc_to_len(u8::MAX), None);
}

#[test]
fn lengths_without_dlc_are_invalid() {
    for len in [9, 13, 33, 63, 65] {
        assert_eq!(len_to_dlc(len), None, "len {len}");
    }
}
