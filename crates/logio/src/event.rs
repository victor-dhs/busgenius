//! Events stored in a native log.

use busgenius_core::CanFrame;

/// One entry of a native log: a frame, or a marker for frames lost before recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogEvent {
    /// A recorded frame.
    Frame(CanFrame),
    /// A gap: `lost` frames of `channel` were missed at `timestamp_us`.
    Gap {
        /// Channel concerned.
        channel: u8,
        /// Position of the gap, in microseconds relative to the session start.
        timestamp_us: u64,
        /// Number of frames lost.
        lost: u32,
    },
}
