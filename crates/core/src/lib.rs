//! Core types shared by every Busgenius crate: CAN identifiers, frames and DLC helpers.

mod dlc;
mod error;
mod frame;
mod id;
mod timestamp;

pub use dlc::{dlc_to_len, len_to_dlc};
pub use error::FrameError;
pub use frame::{CanFrame, Direction, FrameFlags, MAX_PAYLOAD};
pub use id::CanId;
pub use timestamp::TimestampSource;
