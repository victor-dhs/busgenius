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

/// Opens the hardware interface called `name` (e.g. `pcan:usb1`) with `config`.
///
/// # Errors
///
/// [`DriverError::InvalidChannel`] if `name` is not a known interface name, or the error
/// returned by the driver when opening the channel.
pub fn open_by_name(
    name: &str,
    config: &ChannelConfig,
) -> Result<Box<dyn CanInterface>, DriverError> {
    if name.starts_with("pcan:") {
        let mut interface = PcanInterface::new(name)?;
        interface.open(config)?;
        Ok(Box::new(interface))
    } else {
        Err(DriverError::InvalidChannel(name.to_owned()))
    }
}
