//! Batches of frames shared by every subscriber of an acquisition.

use std::sync::Arc;

use busgenius_core::CanFrame;

/// A group of consecutive frames emitted by one acquisition.
///
/// Cloning is constant-time: every subscriber shares the same `frames` allocation.
#[derive(Debug, Clone)]
pub struct Batch {
    /// Sequence number within the acquisition, from 0, without gaps on the sender side.
    pub seq: u64,
    /// Channel of the acquisition that emitted the batch.
    pub channel: u8,
    /// Number of frames emitted by the acquisition before this batch.
    ///
    /// A subscriber detects exactly how many frames it missed between two batches it
    /// received by comparing this index with the end of the previous batch.
    pub first_frame_index: u64,
    /// Frames in reception order (possibly empty for the final batch of an acquisition).
    pub frames: Arc<[CanFrame]>,
}
