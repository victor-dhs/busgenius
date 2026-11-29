//! Tests for `CanId`.

use busgenius_core::{CanId, FrameError};

#[test]
fn standard_id_accepts_max_value() {
    let id = CanId::standard(0x7FF).unwrap();
    assert_eq!(id.raw(), 0x7FF);
    assert!(!id.is_extended());
}

#[test]
fn standard_id_rejects_overflow() {
    assert_eq!(CanId::standard(0x800), Err(FrameError::IdOutOfRange(0x800)));
}

#[test]
fn extended_id_accepts_max_value() {
    let id = CanId::extended(0x1FFF_FFFF).unwrap();
    assert_eq!(id.raw(), 0x1FFF_FFFF);
    assert!(id.is_extended());
}

#[test]
fn extended_id_rejects_overflow() {
    assert_eq!(
        CanId::extended(0x2000_0000),
        Err(FrameError::IdOutOfRange(0x2000_0000))
    );
}

#[test]
fn same_raw_value_differs_by_format() {
    assert_ne!(
        CanId::standard(0x100).unwrap(),
        CanId::extended(0x100).unwrap()
    );
}
