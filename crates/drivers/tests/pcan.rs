//! CI tests for the PCAN driver: none of them needs the PEAK DLL or an adapter.

use std::time::Duration;

use busgenius_drivers::{
    BusState, CanInterface, ChannelConfig, DriverError, PcanInterface, attached_channels,
};

fn expected_unsupported(what: &'static str) -> DriverError {
    DriverError::Unsupported(what)
}

#[test]
fn invalid_channel_names_are_rejected_without_loading_the_dll() {
    assert_eq!(
        PcanInterface::new("pcan:usb0").err(),
        Some(DriverError::InvalidChannel("pcan:usb0".into()))
    );
    assert_eq!(PcanInterface::new("pcan:usb3").unwrap().name(), "pcan:usb3");
}

#[test]
fn fd_and_unknown_bitrates_are_refused_before_touching_the_hardware() {
    let mut iface = PcanInterface::new("pcan:usb16").unwrap();
    let fd = ChannelConfig {
        data_bitrate: Some(2_000_000),
        ..ChannelConfig::default()
    };
    assert_eq!(iface.open(&fd), Err(expected_unsupported("CAN FD")));
    let odd = ChannelConfig {
        bitrate: 333_333,
        ..ChannelConfig::default()
    };
    assert_eq!(iface.open(&odd), Err(expected_unsupported("bit rate")));
}

#[test]
fn closed_interface_reports_closed_and_not_open() {
    let mut iface = PcanInterface::new("pcan:usb1").unwrap();
    assert_eq!(iface.status().unwrap().state, BusState::Closed);
    assert_eq!(iface.recv(Duration::ZERO), Err(DriverError::NotOpen));
    assert!(iface.close().is_ok());
}

#[test]
fn attached_channels_never_panics() {
    let _ = attached_channels();
}

#[test]
fn open_by_name_refuses_unknown_and_invalid_names() {
    let config = ChannelConfig::default();
    assert_eq!(
        busgenius_drivers::open_by_name("foo:1", &config).err(),
        Some(DriverError::InvalidChannel("foo:1".into()))
    );
    assert_eq!(
        busgenius_drivers::open_by_name("virtual", &config).err(),
        Some(DriverError::InvalidChannel("virtual".into()))
    );
    assert_eq!(
        busgenius_drivers::open_by_name("pcan:usb0", &config).err(),
        Some(DriverError::InvalidChannel("pcan:usb0".into()))
    );
}
