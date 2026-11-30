//! Tests for the virtual bus driver.

use std::time::{Duration, Instant};

use busgenius_core::{CanFrame, CanId, Direction};
use busgenius_drivers::{
    BusState, CanInterface, ChannelConfig, DriverError, VirtualBus, VirtualInterface,
};

const TIMEOUT: Duration = Duration::from_millis(500);
const SHORT: Duration = Duration::from_millis(50);

fn open_node(bus: &VirtualBus, config: ChannelConfig) -> VirtualInterface {
    let mut node = bus.connect();
    node.open(&config).unwrap();
    node
}

fn frame(raw: u16) -> CanFrame {
    let [low, _] = raw.to_le_bytes();
    CanFrame::classic(CanId::standard(raw).unwrap(), &[low]).unwrap()
}

#[test]
fn two_nodes_exchange_a_classic_frame() {
    let bus = VirtualBus::new();
    let mut a = open_node(&bus, ChannelConfig::default());
    let mut b = open_node(&bus, ChannelConfig::default());

    a.send(&frame(0x123)).unwrap();

    let received = b.recv(TIMEOUT).unwrap().unwrap();
    assert_eq!(received.id(), CanId::standard(0x123).unwrap());
    assert_eq!(received.data(), &[0x23]);
    assert_eq!(received.direction(), Direction::Rx);
}

#[test]
fn fd_frame_of_64_bytes_round_trips() {
    let bus = VirtualBus::new();
    let mut a = open_node(&bus, ChannelConfig::default());
    let mut b = open_node(&bus, ChannelConfig::default());
    let payload: Vec<u8> = (0..64).collect();
    let fd = CanFrame::fd(CanId::extended(0x18FE_F100).unwrap(), &payload, true).unwrap();

    a.send(&fd).unwrap();

    let received = b.recv(TIMEOUT).unwrap().unwrap();
    assert!(received.is_fd());
    assert!(received.flags().contains(busgenius_core::FrameFlags::BRS));
    assert_eq!(received.data(), payload.as_slice());
}

#[test]
fn sender_does_not_receive_its_own_frame_without_echo() {
    let bus = VirtualBus::new();
    let mut a = open_node(&bus, ChannelConfig::default());
    let _b = open_node(&bus, ChannelConfig::default());

    a.send(&frame(1)).unwrap();

    assert_eq!(a.recv(SHORT).unwrap(), None);
}

#[test]
fn frame_is_broadcast_to_every_other_node() {
    let bus = VirtualBus::new();
    let mut a = open_node(&bus, ChannelConfig::default());
    let mut b = open_node(&bus, ChannelConfig::default());
    let mut c = open_node(&bus, ChannelConfig::default());

    a.send(&frame(2)).unwrap();

    assert!(b.recv(TIMEOUT).unwrap().is_some());
    assert!(c.recv(TIMEOUT).unwrap().is_some());
    assert_eq!(a.recv(SHORT).unwrap(), None);
}

#[test]
fn tx_echo_returns_a_copy_marked_tx() {
    let bus = VirtualBus::new();
    let echo = ChannelConfig {
        tx_echo: true,
        ..ChannelConfig::default()
    };
    let mut a = open_node(&bus, echo);
    let mut b = open_node(&bus, ChannelConfig::default());

    a.send(&frame(3)).unwrap();

    assert_eq!(a.recv(TIMEOUT).unwrap().unwrap().direction(), Direction::Tx);
    assert_eq!(b.recv(TIMEOUT).unwrap().unwrap().direction(), Direction::Rx);
}

#[test]
fn listen_only_node_cannot_send_but_receives() {
    let bus = VirtualBus::new();
    let listen_only = ChannelConfig {
        listen_only: true,
        ..ChannelConfig::default()
    };
    let mut listener = open_node(&bus, listen_only);
    let mut a = open_node(&bus, ChannelConfig::default());

    assert_eq!(listener.send(&frame(4)), Err(DriverError::ListenOnly));
    a.send(&frame(5)).unwrap();
    assert!(listener.recv(TIMEOUT).unwrap().is_some());
}

#[test]
fn send_and_recv_require_an_open_interface() {
    let bus = VirtualBus::new();
    let mut node = bus.connect();

    assert_eq!(node.send(&frame(6)), Err(DriverError::NotOpen));
    assert_eq!(node.recv(SHORT), Err(DriverError::NotOpen));
}

#[test]
fn send_after_close_fails() {
    let bus = VirtualBus::new();
    let mut a = open_node(&bus, ChannelConfig::default());

    a.close().unwrap();

    assert_eq!(a.send(&frame(7)), Err(DriverError::NotOpen));
}

#[test]
fn closed_node_misses_frames_sent_while_closed() {
    let bus = VirtualBus::new();
    let mut a = open_node(&bus, ChannelConfig::default());
    let mut b = open_node(&bus, ChannelConfig::default());

    b.close().unwrap();
    a.send(&frame(8)).unwrap();
    b.open(&ChannelConfig::default()).unwrap();

    assert_eq!(b.recv(SHORT).unwrap(), None);
}

#[test]
fn opening_twice_fails() {
    let bus = VirtualBus::new();
    let mut a = open_node(&bus, ChannelConfig::default());

    assert_eq!(
        a.open(&ChannelConfig::default()),
        Err(DriverError::AlreadyOpen)
    );
}

#[test]
fn recv_returns_none_on_timeout() {
    let bus = VirtualBus::new();
    let mut a = open_node(&bus, ChannelConfig::default());

    assert_eq!(a.recv(SHORT).unwrap(), None);
}

#[test]
fn timestamps_never_go_backwards() {
    let bus = VirtualBus::new();
    let mut a = open_node(&bus, ChannelConfig::default());
    let mut b = open_node(&bus, ChannelConfig::default());

    for raw in 0..5 {
        a.send(&frame(raw)).unwrap();
        std::thread::sleep(Duration::from_millis(1));
    }

    let stamps: Vec<u64> = (0..5)
        .map(|_| b.recv(TIMEOUT).unwrap().unwrap().timestamp_us())
        .collect();
    assert!(
        stamps.windows(2).all(|pair| pair[0] <= pair[1]),
        "{stamps:?}"
    );
    assert!(stamps[4] > stamps[0], "{stamps:?}");
}

#[test]
fn status_follows_open_state() {
    let bus = VirtualBus::new();
    let mut node = bus.connect();

    assert_eq!(node.status().unwrap().state, BusState::Closed);
    node.open(&ChannelConfig::default()).unwrap();
    assert_eq!(node.status().unwrap().state, BusState::ErrorActive);
}

#[test]
fn capabilities_advertise_fd_and_listen_only() {
    let caps = VirtualBus::new().connect().capabilities();

    assert!(caps.fd);
    assert!(caps.listen_only);
    assert!(caps.hardware_timestamp);
    assert!(!caps.error_counters);
    assert!(!caps.bus_load);
}

#[test]
fn receiver_sees_monotonic_timestamps_with_concurrent_senders() {
    let bus = VirtualBus::new();
    let mut receiver = open_node(&bus, ChannelConfig::default());
    let senders: Vec<_> = (0..2)
        .map(|_| {
            let mut node = open_node(&bus, ChannelConfig::default());
            std::thread::spawn(move || {
                for raw in 0..500 {
                    node.send(&frame(raw)).unwrap();
                }
            })
        })
        .collect();
    for sender in senders {
        sender.join().unwrap();
    }

    let stamps: Vec<u64> = (0..1_000)
        .map(|_| receiver.recv(TIMEOUT).unwrap().unwrap().timestamp_us())
        .collect();
    assert!(stamps.windows(2).all(|pair| pair[0] <= pair[1]));
}

#[test]
fn interface_can_receive_on_another_thread() {
    let bus = VirtualBus::new();
    let mut receiver = open_node(&bus, ChannelConfig::default());
    let mut sender = open_node(&bus, ChannelConfig::default());

    let reader = std::thread::spawn(move || receiver.recv(TIMEOUT).unwrap());
    sender.send(&frame(9)).unwrap();

    assert!(reader.join().unwrap().is_some());
}

#[test]
fn dropped_node_is_unregistered() {
    let bus = VirtualBus::new();
    let mut a = open_node(&bus, ChannelConfig::default());
    let mut b = open_node(&bus, ChannelConfig::default());
    drop(open_node(&bus, ChannelConfig::default()));

    a.send(&frame(10)).unwrap();

    assert!(b.recv(TIMEOUT).unwrap().is_some());
}

#[test]
fn echo_matches_the_delivered_frame() {
    let bus = VirtualBus::new();
    let echo = ChannelConfig {
        tx_echo: true,
        ..ChannelConfig::default()
    };
    let mut a = open_node(&bus, echo);
    let mut b = open_node(&bus, ChannelConfig::default());

    a.send(&frame(11)).unwrap();

    let echoed = a.recv(TIMEOUT).unwrap().unwrap();
    let delivered = b.recv(TIMEOUT).unwrap().unwrap();
    assert_eq!(echoed.with_direction(Direction::Rx), delivered);
}

#[test]
fn buses_sharing_an_epoch_share_their_time_base() {
    // Back-date the epoch by 10 s, or by whatever the platform allows (uptime may be short).
    let now = Instant::now();
    let (epoch, offset) = [10, 1]
        .into_iter()
        .find_map(|secs| {
            now.checked_sub(Duration::from_secs(secs))
                .map(|epoch| (epoch, secs))
        })
        .unwrap_or((now, 0));
    let (bus_a, bus_b) = (VirtualBus::with_epoch(epoch), VirtualBus::with_epoch(epoch));
    let (mut tx_a, mut rx_a) = (
        open_node(&bus_a, ChannelConfig::default()),
        open_node(&bus_a, ChannelConfig::default()),
    );
    let (mut tx_b, mut rx_b) = (
        open_node(&bus_b, ChannelConfig::default()),
        open_node(&bus_b, ChannelConfig::default()),
    );

    tx_a.send(&frame(12)).unwrap();
    tx_b.send(&frame(13)).unwrap();

    let ts_a = rx_a.recv(TIMEOUT).unwrap().unwrap().timestamp_us();
    let ts_b = rx_b.recv(TIMEOUT).unwrap().unwrap().timestamp_us();
    assert!(ts_a >= offset * 1_000_000, "{ts_a}");
    assert!(ts_b >= offset * 1_000_000, "{ts_b}");
    assert!(ts_a.abs_diff(ts_b) < 1_000_000, "{ts_a} vs {ts_b}");
}

#[test]
fn new_driver_errors_have_readable_messages() {
    assert_eq!(
        DriverError::Unavailable("PCANBasic.dll not found: install the PEAK drivers").to_string(),
        "PCANBasic.dll not found: install the PEAK drivers"
    );
    assert_eq!(
        DriverError::Pcan {
            code: 0x1400,
            text: "hardware handle is invalid".into()
        }
        .to_string(),
        "PCAN error 0x1400: hardware handle is invalid"
    );
    assert_eq!(
        DriverError::InvalidChannel("pcan:usb0".into()).to_string(),
        "invalid channel name: pcan:usb0"
    );
}
