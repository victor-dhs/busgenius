//! Tests for the acquisition thread.

use std::thread;
use std::time::{Duration, Instant};

use busgenius_core::{CanFrame, CanId};
use busgenius_drivers::{CanInterface, ChannelConfig, VirtualBus, VirtualInterface};
use busgenius_engine::{Acquisition, Generator};

fn open_node(bus: &VirtualBus) -> VirtualInterface {
    let mut node = bus.connect();
    node.open(&ChannelConfig::default()).unwrap();
    node
}

fn wait_for(deadline: Duration, mut condition: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + deadline;
    while Instant::now() < deadline {
        if condition() {
            return true;
        }
        thread::sleep(Duration::from_millis(10));
    }
    false
}

#[test]
fn counts_every_received_frame() {
    let bus = VirtualBus::new();
    let acquisition = Acquisition::spawn(Box::new(open_node(&bus))).unwrap();
    let mut sender = open_node(&bus);
    let frame = CanFrame::classic(CanId::standard(0x100).unwrap(), &[1, 2]).unwrap();

    for _ in 0..500 {
        sender.send(&frame).unwrap();
    }

    assert!(
        wait_for(Duration::from_secs(2), || acquisition.stats().frames_rx
            == 500),
        "{:?}",
        acquisition.stats()
    );
    assert_eq!(acquisition.stats().errors, 0);
}

#[test]
fn reports_frames_per_second_while_traffic_flows() {
    let bus = VirtualBus::new();
    let acquisition = Acquisition::spawn(Box::new(open_node(&bus))).unwrap();
    let _generator = Generator::spawn(Box::new(open_node(&bus)), 500).unwrap();

    assert!(
        wait_for(Duration::from_secs(3), || acquisition
            .stats()
            .frames_per_sec
            > 0.0),
        "{:?}",
        acquisition.stats()
    );
}

#[test]
fn stop_returns_quickly() {
    let bus = VirtualBus::new();
    let acquisition = Acquisition::spawn(Box::new(open_node(&bus))).unwrap();

    let started = Instant::now();
    acquisition.stop();

    assert!(started.elapsed() < Duration::from_millis(500));
}
