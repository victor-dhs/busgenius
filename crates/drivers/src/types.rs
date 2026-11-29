//! Configuration, capabilities and status of a CAN channel.

/// Configuration applied when opening a channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelConfig {
    /// Nominal bit rate in bit/s.
    pub bitrate: u32,
    /// CAN FD data phase bit rate in bit/s, `None` for classic CAN.
    pub data_bitrate: Option<u32>,
    /// Listen-only: never transmit nor acknowledge frames.
    pub listen_only: bool,
    /// Deliver a copy of each transmitted frame back to the sender, marked `Tx`.
    pub tx_echo: bool,
}

impl Default for ChannelConfig {
    fn default() -> Self {
        Self {
            bitrate: 500_000,
            data_bitrate: None,
            listen_only: false,
            tx_echo: false,
        }
    }
}

/// Features offered by a driver or an adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    /// CAN FD frames.
    pub fd: bool,
    /// Listen-only mode.
    pub listen_only: bool,
    /// Timestamps taken by the adapter rather than by the host.
    pub hardware_timestamp: bool,
    /// Transmit and receive error counters (TEC/REC).
    pub error_counters: bool,
    /// Bus load measured by the adapter.
    pub bus_load: bool,
}

/// State of the CAN controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusState {
    /// Normal operation.
    ErrorActive,
    /// Error counters above 127: the controller no longer sends active error flags.
    ErrorPassive,
    /// Transmit error counter above 255: the controller left the bus.
    BusOff,
    /// The channel is not open.
    Closed,
}

/// Snapshot of the controller status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusStatus {
    /// Controller state.
    pub state: BusState,
    /// Transmit error counter, when the adapter reports it.
    pub tec: Option<u8>,
    /// Receive error counter, when the adapter reports it.
    pub rec: Option<u8>,
}
