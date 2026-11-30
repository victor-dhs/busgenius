//! PCAN-Basic driver (PEAK-System adapters).

mod convert;
mod ffi;

use std::time::Duration;

use busgenius_core::CanFrame;

use crate::{BusState, BusStatus, CanInterface, Capabilities, ChannelConfig, DriverError};

/// A PCAN-USB channel (`pcan:usb1` … `pcan:usb16`) driven through PCAN-Basic.
///
/// Creating the interface does not touch the PEAK DLL; `PCANBasic.dll` is loaded by the
/// first [`CanInterface::open`] (or [`attached_channels`]) call.
pub struct PcanInterface {
    name: String,
    handle: u16,
    open: Option<Open>,
}

impl PcanInterface {
    /// Creates the interface for `name` (`pcan:usb1` … `pcan:usb16`).
    ///
    /// # Errors
    ///
    /// [`DriverError::InvalidChannel`] if `name` is not a PCAN channel name.
    pub fn new(name: &str) -> Result<Self, DriverError> {
        let handle = convert::parse_channel_name(name)
            .ok_or_else(|| DriverError::InvalidChannel(name.to_owned()))?;
        Ok(Self {
            name: name.to_owned(),
            handle,
            open: None,
        })
    }

    /// The channel name, e.g. `pcan:usb1`.
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl CanInterface for PcanInterface {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            fd: false,
            listen_only: true,
            hardware_timestamp: true,
            error_counters: false,
            bus_load: false,
        }
    }

    fn open(&mut self, config: &ChannelConfig) -> Result<(), DriverError> {
        if self.open.is_some() {
            return Err(DriverError::AlreadyOpen);
        }
        if config.data_bitrate.is_some() {
            return Err(DriverError::Unsupported("CAN FD"));
        }
        let btr0btr1 =
            convert::btr0btr1(config.bitrate).ok_or(DriverError::Unsupported("bit rate"))?;
        self.open = Some(Open::start(self.handle, btr0btr1, config)?);
        Ok(())
    }

    fn close(&mut self) -> Result<(), DriverError> {
        match self.open.take() {
            Some(open) => open.stop(),
            None => Ok(()),
        }
    }

    fn recv(&mut self, timeout: Duration) -> Result<Option<CanFrame>, DriverError> {
        self.open
            .as_mut()
            .ok_or(DriverError::NotOpen)?
            .recv(timeout)
    }

    fn send(&mut self, frame: &CanFrame) -> Result<(), DriverError> {
        self.open.as_mut().ok_or(DriverError::NotOpen)?.send(frame)
    }

    fn status(&self) -> Result<BusStatus, DriverError> {
        let state = match &self.open {
            Some(open) => open.state()?,
            None => BusState::Closed,
        };
        Ok(BusStatus {
            state,
            tec: None,
            rec: None,
        })
    }
}

impl Drop for PcanInterface {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

/// Availability of an attached PCAN channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PcanCondition {
    /// The channel can be opened.
    Available,
    /// The channel is used by another application.
    Occupied,
    /// The channel is used by PCAN-View and can be shared with it.
    PcanView,
    /// The channel cannot be used.
    Unavailable,
}

/// An attached PCAN channel, as listed by [`attached_channels`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PcanChannelInfo {
    /// Channel name, e.g. `pcan:usb1`.
    pub name: String,
    /// Hardware name, e.g. `PCAN-USB Pro FD`.
    pub hardware: String,
    /// Channel number on the device, from 1.
    pub device_channel: u8,
    /// Device identifier set by the user.
    pub device_id: u32,
    /// Whether the channel supports CAN FD.
    pub fd: bool,
    /// Availability.
    pub condition: PcanCondition,
}

/// Lists the PCAN-USB channels attached to this computer.
///
/// Returns an empty list on platforms other than Windows.
///
/// # Errors
///
/// [`DriverError::Unavailable`] if `PCANBasic.dll` is missing, or [`DriverError::Pcan`].
pub fn attached_channels() -> Result<Vec<PcanChannelInfo>, DriverError> {
    imp::attached_channels()
}

use imp::Open;

#[cfg(windows)]
mod imp {
    use std::time::{Duration, Instant};

    use busgenius_core::CanFrame;

    use super::convert::{
        ReadOutcome, Received, WriteOutcome, bus_state, channel_name, classify_read,
        classify_write, frame_to_msg, msg_to_frame, timestamp_us,
    };
    use super::ffi::*;
    use super::{PcanChannelInfo, PcanCondition};
    use crate::{BusState, ChannelConfig, DriverError};

    /// Consecutive bus-state-only reads tolerated before handling the queue as empty, so a
    /// driver that keeps reporting bus bits can never make `recv` spin past its deadline.
    const MAX_BUS_ONLY_READS: u32 = 16;

    /// An initialized channel.
    pub(super) struct Open {
        lib: &'static PcanLib,
        handle: u16,
        listen_only: bool,
        /// Unregistered from the driver before being dropped (see `stop`).
        event: Event,
    }

    fn pcan_error(lib: &PcanLib, code: u32) -> DriverError {
        DriverError::Pcan {
            code,
            text: lib.error_text(code),
        }
    }

    impl Open {
        /// Spec §5.1 "Ouverture", steps 3 to 7.
        pub(super) fn start(
            handle: u16,
            btr0btr1: u16,
            config: &ChannelConfig,
        ) -> Result<Self, DriverError> {
            let lib = library()?;

            // 3. Listen-only must be configured before the initialization. Clearing it is
            // done too, so reopening in normal mode after a listen-only session is reliable;
            // a failure to clear is harmless (the channel default is off).
            let mode = if config.listen_only {
                PCAN_PARAMETER_ON
            } else {
                PCAN_PARAMETER_OFF
            };
            let code = lib.set_u32(handle, PCAN_LISTEN_ONLY, mode);
            if code != PCAN_ERROR_OK && config.listen_only {
                return Err(pcan_error(lib, code));
            }

            // 4. Initialization.
            let code = lib.initialize(handle, btr0btr1);
            if code != PCAN_ERROR_OK {
                return Err(pcan_error(lib, code));
            }

            // 5-7. Any failure from here on releases the channel.
            configure(lib, handle, config).inspect_err(|_| {
                lib.uninitialize(handle);
            })
        }

        /// Unregisters the event and releases the channel; the event is closed afterwards.
        pub(super) fn stop(self) -> Result<(), DriverError> {
            self.lib.clear_receive_event(self.handle);
            let code = self.lib.uninitialize(self.handle);
            if code == PCAN_ERROR_OK {
                Ok(())
            } else {
                Err(pcan_error(self.lib, code))
            }
        }

        pub(super) fn recv(&mut self, timeout: Duration) -> Result<Option<CanFrame>, DriverError> {
            let start = Instant::now();
            // `None`: the timeout is too large to represent, i.e. no practical deadline.
            let deadline = start.checked_add(timeout);
            let mut expired = false;
            let mut bus_only_reads = 0;
            loop {
                let (code, msg, timestamp) = self.lib.read(self.handle);
                let outcome = match classify_read(code) {
                    ReadOutcome::Bus if bus_only_reads < MAX_BUS_ONLY_READS => {
                        bus_only_reads += 1;
                        continue;
                    }
                    ReadOutcome::Bus => ReadOutcome::Empty,
                    outcome => outcome,
                };
                bus_only_reads = 0;
                match outcome {
                    ReadOutcome::Message => match msg_to_frame(&msg, timestamp_us(&timestamp))? {
                        Received::Frame(frame) => return Ok(Some(frame)),
                        Received::Skip => {}
                    },
                    ReadOutcome::Overrun => return Err(DriverError::Overrun),
                    ReadOutcome::Disconnected => return Err(DriverError::Disconnected),
                    ReadOutcome::Failed(code) => return Err(pcan_error(self.lib, code)),
                    ReadOutcome::Empty | ReadOutcome::Bus => {
                        if expired {
                            return Ok(None);
                        }
                        let remaining = match deadline {
                            Some(deadline) => deadline.saturating_duration_since(Instant::now()),
                            None => Duration::MAX,
                        };
                        if remaining.is_zero() {
                            return Ok(None);
                        }
                        // On timeout, read one last time (a message may have arrived just
                        // before the deadline), then give up.
                        expired = !self.event.wait(remaining)
                            && deadline.is_some_and(|d| Instant::now() >= d);
                    }
                }
            }
        }

        pub(super) fn send(&mut self, frame: &CanFrame) -> Result<(), DriverError> {
            if self.listen_only {
                return Err(DriverError::ListenOnly);
            }
            let msg = frame_to_msg(frame)?;
            match classify_write(self.lib.write(self.handle, &msg)) {
                WriteOutcome::Sent => Ok(()),
                WriteOutcome::Full => Err(DriverError::TxFull),
                WriteOutcome::Disconnected => Err(DriverError::Disconnected),
                WriteOutcome::Failed(code) => Err(pcan_error(self.lib, code)),
            }
        }

        pub(super) fn state(&self) -> Result<BusState, DriverError> {
            let code = self.lib.status(self.handle);
            match classify_read(code) {
                ReadOutcome::Disconnected => Err(DriverError::Disconnected),
                _ => Ok(bus_state(code)),
            }
        }
    }

    /// Spec §5.1 "Ouverture", steps 5 to 7, on an initialized channel.
    fn configure(
        lib: &'static PcanLib,
        handle: u16,
        config: &ChannelConfig,
    ) -> Result<Open, DriverError> {
        // 5. Error frames are delivered as `CanFrame::error`; status frames keep their default.
        let code = lib.set_u32(handle, PCAN_ALLOW_ERROR_FRAMES, PCAN_PARAMETER_ON);
        if code != PCAN_ERROR_OK {
            return Err(pcan_error(lib, code));
        }

        // 6. Transmit echo.
        if config.tx_echo {
            match lib.set_u32(handle, PCAN_ALLOW_ECHO_FRAMES, PCAN_PARAMETER_ON) {
                PCAN_ERROR_OK => {}
                PCAN_ERROR_ILLPARAMTYPE => return Err(DriverError::Unsupported("tx echo")),
                code => return Err(pcan_error(lib, code)),
            }
        }

        // 7. Receive event.
        let event =
            Event::new().ok_or(DriverError::Unavailable("cannot create a Windows event"))?;
        let code = lib.set_receive_event(handle, &event);
        if code != PCAN_ERROR_OK {
            return Err(pcan_error(lib, code));
        }

        Ok(Open {
            lib,
            handle,
            listen_only: config.listen_only,
            event,
        })
    }

    pub(super) fn attached_channels() -> Result<Vec<PcanChannelInfo>, DriverError> {
        let lib = library()?;
        match lib.channel_informations() {
            Ok(channels) => Ok(channels.iter().filter_map(channel_info).collect()),
            Err(PCAN_ERROR_ILLPARAMTYPE) => Ok(conditions_fallback(lib)),
            Err(code) => Err(pcan_error(lib, code)),
        }
    }

    fn channel_info(info: &TpcanChannelInformation) -> Option<PcanChannelInfo> {
        let name = channel_name(info.channel_handle)?;
        let hardware_len = info
            .device_name
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(info.device_name.len());
        Some(PcanChannelInfo {
            name,
            hardware: String::from_utf8_lossy(&info.device_name[..hardware_len]).into_owned(),
            device_channel: info.controller_number.saturating_add(1),
            device_id: info.device_id,
            fd: info.device_features & FEATURE_FD_CAPABLE != 0,
            condition: condition(info.channel_condition),
        })
    }

    /// Older DLLs without `PCAN_ATTACHED_CHANNELS`: probe each USB handle.
    fn conditions_fallback(lib: &PcanLib) -> Vec<PcanChannelInfo> {
        (1..=16)
            .filter_map(|n| {
                let name = format!("pcan:usb{n}");
                let handle = super::convert::parse_channel_name(&name)?;
                let code = lib.get_u32(handle, PCAN_CHANNEL_CONDITION).ok()?;
                (code != PCAN_CHANNEL_UNAVAILABLE).then(|| PcanChannelInfo {
                    name,
                    hardware: "PCAN-USB".to_owned(),
                    device_channel: 1,
                    device_id: 0,
                    fd: false,
                    condition: condition(code),
                })
            })
            .collect()
    }

    fn condition(code: u32) -> PcanCondition {
        match code {
            PCAN_CHANNEL_AVAILABLE => PcanCondition::Available,
            PCAN_CHANNEL_OCCUPIED => PcanCondition::Occupied,
            PCAN_CHANNEL_PCANVIEW => PcanCondition::PcanView,
            _ => PcanCondition::Unavailable,
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::time::Duration;

    use busgenius_core::CanFrame;

    use super::PcanChannelInfo;
    use crate::{BusState, ChannelConfig, DriverError};

    /// Never constructed: PCAN-Basic only exists on Windows.
    pub(super) enum Open {}

    impl Open {
        pub(super) fn start(
            _handle: u16,
            _btr0btr1: u16,
            _config: &ChannelConfig,
        ) -> Result<Self, DriverError> {
            Err(DriverError::Unsupported("PCAN on this OS"))
        }

        pub(super) fn stop(self) -> Result<(), DriverError> {
            match self {}
        }

        pub(super) fn recv(&mut self, _timeout: Duration) -> Result<Option<CanFrame>, DriverError> {
            match *self {}
        }

        pub(super) fn send(&mut self, _frame: &CanFrame) -> Result<(), DriverError> {
            match *self {}
        }

        pub(super) fn state(&self) -> Result<BusState, DriverError> {
            match *self {}
        }
    }

    pub(super) fn attached_channels() -> Result<Vec<PcanChannelInfo>, DriverError> {
        Ok(Vec::new())
    }
}
