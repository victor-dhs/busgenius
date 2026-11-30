//! Errors returned by CAN interfaces.

use busgenius_core::FrameError;

/// Error returned by a [`crate::CanInterface`] operation.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DriverError {
    /// The interface must be opened first.
    #[error("interface is not open")]
    NotOpen,
    /// The interface is already open.
    #[error("interface is already open")]
    AlreadyOpen,
    /// Transmission refused because the channel is in listen-only mode.
    #[error("channel is in listen-only mode")]
    ListenOnly,
    /// The driver or adapter does not support the requested feature.
    #[error("unsupported: {0}")]
    Unsupported(&'static str),
    /// The adapter or the bus went away.
    #[error("interface disconnected")]
    Disconnected,
    /// An invalid frame was built or received.
    #[error(transparent)]
    Frame(#[from] FrameError),
    /// The driver backend is not available on this system.
    #[error("{0}")]
    Unavailable(&'static str),
    /// An error reported by the PCAN-Basic library.
    #[error("PCAN error 0x{code:X}: {text}")]
    Pcan {
        /// Raw PCAN-Basic status code.
        code: u32,
        /// Human-readable description of the status code.
        text: String,
    },
    /// Frames were lost by the adapter or the driver.
    #[error("receive overrun: frames were lost by the adapter or driver")]
    Overrun,
    /// The transmit queue is full.
    #[error("transmit queue full, retry later")]
    TxFull,
    /// The channel name is not recognized.
    #[error("invalid channel name: {0}")]
    InvalidChannel(String),
}
