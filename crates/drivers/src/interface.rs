//! The driver abstraction (ADR-004).

use std::time::Duration;

use busgenius_core::CanFrame;

use crate::error::DriverError;
use crate::types::{BusStatus, Capabilities, ChannelConfig};

/// A CAN channel provided by a driver (PCAN, CANable, virtual bus…).
///
/// An interface is used by a single thread at a time; it only needs to be `Send`.
pub trait CanInterface: Send {
    /// Features supported by this interface.
    fn capabilities(&self) -> Capabilities;

    /// Opens the channel with `config`.
    ///
    /// # Errors
    ///
    /// [`DriverError::AlreadyOpen`] if the channel is open, or a driver-specific error.
    fn open(&mut self, config: &ChannelConfig) -> Result<(), DriverError>;

    /// Closes the channel. Closing a closed channel does nothing.
    ///
    /// # Errors
    ///
    /// A driver-specific error.
    fn close(&mut self) -> Result<(), DriverError>;

    /// Waits up to `timeout` for the next frame. Returns `Ok(None)` on timeout.
    ///
    /// A zero `timeout` is a non-blocking poll: it returns a frame if one is already
    /// available and `Ok(None)` otherwise. Drivers must never treat zero as "wait forever".
    ///
    /// The frame timestamp is in microseconds, monotonic, and counted from the driver's own
    /// origin; hardware counter wrap-arounds are already unwrapped. Converting it to the
    /// session t0 is the acquisition's job (spec §5.1, "Base de temps").
    ///
    /// # Errors
    ///
    /// [`DriverError::NotOpen`], [`DriverError::Disconnected`] or a driver-specific error.
    fn recv(&mut self, timeout: Duration) -> Result<Option<CanFrame>, DriverError>;

    /// Transmits `frame`.
    ///
    /// # Errors
    ///
    /// [`DriverError::NotOpen`], [`DriverError::ListenOnly`] or a driver-specific error.
    fn send(&mut self, frame: &CanFrame) -> Result<(), DriverError>;

    /// Current controller status.
    ///
    /// # Errors
    ///
    /// A driver-specific error.
    fn status(&self) -> Result<BusStatus, DriverError>;
}
