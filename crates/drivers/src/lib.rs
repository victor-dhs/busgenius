//! CAN interface abstraction ([`CanInterface`]) and driver implementations.

mod error;
mod interface;
mod pcan;
mod types;
mod virtual_bus;

pub use error::DriverError;
pub use interface::CanInterface;
pub use pcan::{PcanChannelInfo, PcanCondition, PcanInterface, attached_channels};
pub use types::{BusState, BusStatus, Capabilities, ChannelConfig};
pub use virtual_bus::{VirtualBus, VirtualInterface};
