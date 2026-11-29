//! Tests for `TimestampSource`.

use busgenius_core::TimestampSource;

#[test]
fn timestamp_source_round_trips_through_u8() {
    for source in [
        TimestampSource::Hardware,
        TimestampSource::HostMonotonic,
        TimestampSource::HostCoarse,
    ] {
        assert_eq!(TimestampSource::from_u8(source.to_u8()), Some(source));
    }
    assert_eq!(TimestampSource::Hardware.to_u8(), 0);
    assert_eq!(TimestampSource::HostCoarse.to_u8(), 2);
    assert_eq!(TimestampSource::from_u8(3), None);
    assert_eq!(TimestampSource::default(), TimestampSource::Hardware);
}
