//! CAN identifiers (11-bit standard and 29-bit extended).

use crate::error::FrameError;

/// A validated CAN identifier.
///
/// The fields are private, so an out-of-range identifier cannot be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CanId {
    raw: u32,
    extended: bool,
}

impl CanId {
    /// Largest standard (11-bit) identifier.
    pub const MAX_STANDARD: u16 = 0x7FF;
    /// Largest extended (29-bit) identifier.
    pub const MAX_EXTENDED: u32 = 0x1FFF_FFFF;

    /// Identifier `0x000` in standard format, used for error frames.
    pub(crate) const ZERO: Self = Self {
        raw: 0,
        extended: false,
    };

    /// Builds a standard (11-bit) identifier.
    ///
    /// # Errors
    ///
    /// [`FrameError::IdOutOfRange`] if `raw` is above `0x7FF`.
    pub fn standard(raw: u16) -> Result<Self, FrameError> {
        if raw > Self::MAX_STANDARD {
            return Err(FrameError::IdOutOfRange(u32::from(raw)));
        }
        Ok(Self {
            raw: u32::from(raw),
            extended: false,
        })
    }

    /// Builds an extended (29-bit) identifier.
    ///
    /// # Errors
    ///
    /// [`FrameError::IdOutOfRange`] if `raw` is above `0x1FFF_FFFF`.
    pub fn extended(raw: u32) -> Result<Self, FrameError> {
        if raw > Self::MAX_EXTENDED {
            return Err(FrameError::IdOutOfRange(raw));
        }
        Ok(Self {
            raw,
            extended: true,
        })
    }

    /// Raw numeric value of the identifier.
    #[must_use]
    pub fn raw(self) -> u32 {
        self.raw
    }

    /// `true` for a 29-bit identifier.
    #[must_use]
    pub fn is_extended(self) -> bool {
        self.extended
    }
}
