//! CAN and CAN FD frames.

use crate::dlc::len_to_dlc;
use crate::error::FrameError;
use crate::id::CanId;

/// Maximum payload of a CAN FD frame, in bytes.
pub const MAX_PAYLOAD: usize = 64;

/// Maximum payload of a classic CAN frame, in bytes.
const MAX_CLASSIC_PAYLOAD: usize = 8;

bitflags::bitflags! {
    /// Protocol flags carried by a [`CanFrame`].
    ///
    /// Flags are set by the [`CanFrame`] constructors only, which keeps them consistent
    /// (`RTR` never with `FD`, `BRS` and `ESI` only with `FD`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    pub struct FrameFlags: u8 {
        /// CAN FD frame.
        const FD = 1;
        /// Bit rate switch: the data phase uses the data bit rate.
        const BRS = 1 << 1;
        /// Error state indicator: the CAN FD transmitter is error passive.
        const ESI = 1 << 2;
        /// Remote transmission request (classic CAN only).
        const RTR = 1 << 3;
        /// Error frame reported by the controller.
        const ERROR = 1 << 4;
    }
}

/// Whether a frame was received from the bus or transmitted by this tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Direction {
    /// Received from the bus.
    #[default]
    Rx,
    /// Transmitted by this tool.
    Tx,
}

/// A classic CAN or CAN FD frame (FD-ready model, see ADR-003).
///
/// Built through [`CanFrame::classic`], [`CanFrame::fd`], [`CanFrame::remote`] or
/// [`CanFrame::error`], which guarantee a valid payload length and consistent flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanFrame {
    timestamp_us: u64,
    channel: u8,
    id: CanId,
    flags: FrameFlags,
    direction: Direction,
    len: u8,
    data: [u8; MAX_PAYLOAD],
}

impl CanFrame {
    /// Builds a classic CAN data frame (up to 8 bytes).
    ///
    /// # Errors
    ///
    /// [`FrameError::PayloadTooLong`] if `data` is longer than 8 bytes.
    pub fn classic(id: CanId, data: &[u8]) -> Result<Self, FrameError> {
        if data.len() > MAX_CLASSIC_PAYLOAD {
            return Err(FrameError::PayloadTooLong(data.len()));
        }
        Ok(Self::build(id, FrameFlags::empty(), data))
    }

    /// Builds a CAN FD data frame. `brs` enables the bit rate switch.
    ///
    /// # Errors
    ///
    /// - [`FrameError::PayloadTooLong`] if `data` is longer than 64 bytes.
    /// - [`FrameError::InvalidFdLength`] if no DLC encodes `data.len()` (e.g. 9 or 13 bytes).
    pub fn fd(id: CanId, data: &[u8], brs: bool) -> Result<Self, FrameError> {
        if data.len() > MAX_PAYLOAD {
            return Err(FrameError::PayloadTooLong(data.len()));
        }
        let has_dlc = u8::try_from(data.len()).ok().and_then(len_to_dlc).is_some();
        if !has_dlc {
            return Err(FrameError::InvalidFdLength(data.len()));
        }
        let mut flags = FrameFlags::FD;
        if brs {
            flags |= FrameFlags::BRS;
        }
        Ok(Self::build(id, flags, data))
    }

    /// Builds a classic CAN remote frame requesting `dlc` bytes.
    ///
    /// # Errors
    ///
    /// [`FrameError::InvalidDlc`] if `dlc` is above 8.
    pub fn remote(id: CanId, dlc: u8) -> Result<Self, FrameError> {
        if usize::from(dlc) > MAX_CLASSIC_PAYLOAD {
            return Err(FrameError::InvalidDlc(dlc));
        }
        let mut frame = Self::build(id, FrameFlags::RTR, &[]);
        frame.len = dlc;
        Ok(frame)
    }

    /// Builds an error frame reported on `channel`.
    #[must_use]
    pub fn error(channel: u8) -> Self {
        Self::build(CanId::ZERO, FrameFlags::ERROR, &[]).with_channel(channel)
    }

    /// Callers guarantee `data.len() <= MAX_PAYLOAD`.
    fn build(id: CanId, flags: FrameFlags, data: &[u8]) -> Self {
        let mut buffer = [0_u8; MAX_PAYLOAD];
        buffer[..data.len()].copy_from_slice(data);
        Self {
            timestamp_us: 0,
            channel: 0,
            id,
            flags,
            direction: Direction::Rx,
            len: u8::try_from(data.len()).expect("payload length is checked by the constructors"),
            data: buffer,
        }
    }

    /// Returns the frame with its timestamp set, in microseconds since the session start.
    #[must_use]
    pub fn with_timestamp_us(mut self, timestamp_us: u64) -> Self {
        self.timestamp_us = timestamp_us;
        self
    }

    /// Returns the frame with its channel index set.
    #[must_use]
    pub fn with_channel(mut self, channel: u8) -> Self {
        self.channel = channel;
        self
    }

    /// Returns the frame with its direction set.
    #[must_use]
    pub fn with_direction(mut self, direction: Direction) -> Self {
        self.direction = direction;
        self
    }

    /// Returns the frame with its error state indicator set or cleared.
    ///
    /// # Errors
    ///
    /// [`FrameError::EsiWithoutFd`] if the frame is not a CAN FD frame.
    pub fn with_esi(mut self, esi: bool) -> Result<Self, FrameError> {
        if !self.is_fd() {
            return Err(FrameError::EsiWithoutFd);
        }
        self.flags.set(FrameFlags::ESI, esi);
        Ok(self)
    }

    /// Timestamp in microseconds since the session start.
    #[must_use]
    pub fn timestamp_us(&self) -> u64 {
        self.timestamp_us
    }

    /// Channel index.
    #[must_use]
    pub fn channel(&self) -> u8 {
        self.channel
    }

    /// Identifier.
    #[must_use]
    pub fn id(&self) -> CanId {
        self.id
    }

    /// Protocol flags.
    #[must_use]
    pub fn flags(&self) -> FrameFlags {
        self.flags
    }

    /// Received or transmitted.
    #[must_use]
    pub fn direction(&self) -> Direction {
        self.direction
    }

    /// Payload bytes. Always empty for remote and error frames.
    #[must_use]
    pub fn data(&self) -> &[u8] {
        if self.is_remote() {
            &[]
        } else {
            &self.data[..usize::from(self.len)]
        }
    }

    /// Payload length in bytes, i.e. `self.data().len()`. Always 0 for remote and error
    /// frames: the length requested by a remote frame is given by [`CanFrame::dlc`].
    #[must_use]
    pub fn len(&self) -> usize {
        self.data().len()
    }

    /// `true` when the frame carries no payload bytes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data().is_empty()
    }

    /// Data length code (0–15). For a remote frame, the requested length.
    #[must_use]
    pub fn dlc(&self) -> u8 {
        len_to_dlc(self.len).expect("frame length is always encodable as a DLC")
    }

    /// `true` for a CAN FD frame.
    #[must_use]
    pub fn is_fd(&self) -> bool {
        self.flags.contains(FrameFlags::FD)
    }

    /// `true` when the error state indicator is set.
    #[must_use]
    pub fn is_esi(&self) -> bool {
        self.flags.contains(FrameFlags::ESI)
    }

    /// `true` for a remote frame.
    #[must_use]
    pub fn is_remote(&self) -> bool {
        self.flags.contains(FrameFlags::RTR)
    }

    /// `true` for an error frame.
    #[must_use]
    pub fn is_error(&self) -> bool {
        self.flags.contains(FrameFlags::ERROR)
    }
}
