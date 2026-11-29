//! Quality of the time base used to timestamp frames.

/// Where the timestamps of a capture come from (ADR-009).
///
/// It tells how far the timestamps can be trusted: hardware timestamps are taken by the
/// adapter at frame reception, host timestamps are taken when the driver hands the frame
/// over and include scheduling jitter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum TimestampSource {
    /// Timestamps taken by the adapter hardware.
    #[default]
    Hardware = 0,
    /// Timestamps taken by the host from a monotonic, high resolution clock.
    HostMonotonic = 1,
    /// Timestamps taken by the host from a coarse clock.
    HostCoarse = 2,
}

impl TimestampSource {
    /// Stable numeric code of the source, as stored in log files.
    #[must_use]
    pub fn to_u8(self) -> u8 {
        self as u8
    }

    /// Decodes a numeric code, or `None` if it is unknown.
    #[must_use]
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Hardware),
            1 => Some(Self::HostMonotonic),
            2 => Some(Self::HostCoarse),
            _ => None,
        }
    }
}
