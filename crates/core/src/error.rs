//! Errors raised when building CAN identifiers and frames.

/// Error returned when a CAN identifier or frame would be invalid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FrameError {
    /// The identifier does not fit in 11 bits (standard) or 29 bits (extended).
    #[error("CAN identifier {0:#x} is out of range")]
    IdOutOfRange(u32),
    /// The payload is longer than the frame type allows.
    #[error("payload of {0} bytes is too long")]
    PayloadTooLong(usize),
    /// The payload length is not one of the lengths a CAN FD DLC can encode.
    #[error("{0} bytes is not a valid CAN FD payload length")]
    InvalidFdLength(usize),
    /// The DLC is not valid for this frame type.
    #[error("DLC {0} is not valid for this frame")]
    InvalidDlc(u8),
    /// The error state indicator can only be set on a CAN FD frame.
    #[error("the ESI flag requires a CAN FD frame")]
    EsiWithoutFd,
}
