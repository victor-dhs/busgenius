//! Tests for the demo frame generator.

use std::thread;
use std::time::{Duration, Instant};

use busgenius_drivers::{CanInterface, ChannelConfig, VirtualBus, VirtualInterface};
use busgenius_engine::{Acquisition, Generator};

fn open_node(bus: &VirtualBus) -> VirtualInterface {
    let mut node = bus.connect();
    node.open(&ChannelConfig::default()).unwrap();
    node
}

#[test]
fn every_generated_frame_is_received() {
    let bus = VirtualBus::new();
    let acquisition = Acquisition::spawn(Box::new(open_node(&bus))).unwrap();
    let generator = Generator::spawn(Box::new(open_node(&bus)), 2_000).unwrap();

    thread::sleep(Duration::from_millis(300));
    let sent = generator.stop();

    assert!(sent > 0);
    let deadline = Instant::now() + Duration::from_secs(2);
    while acquisition.stats().frames_rx < sent && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(acquisition.stats().frames_rx, sent);
}

#[test]
fn generated_frames_have_incrementing_payloads() {
    let bus = VirtualBus::new();
    let mut receiver = open_node(&bus);
    let generator = Generator::spawn(Box::new(open_node(&bus)), 1_000).unwrap();

    let first = receiver.recv(Duration::from_secs(1)).unwrap().unwrap();
    let second = receiver.recv(Duration::from_secs(1)).unwrap().unwrap();
    generator.stop();

    assert_eq!(first.data(), 0_u64.to_le_bytes());
    assert_eq!(second.data(), 1_u64.to_le_bytes());
    assert_eq!(first.id().raw(), 0);
    assert_eq!(second.id().raw(), 1);
}

#[test]
fn sent_counter_is_readable_while_running() {
    let bus = VirtualBus::new();
    let _receiver = open_node(&bus);
    let generator = Generator::spawn(Box::new(open_node(&bus)), 1_000).unwrap();

    let deadline = Instant::now() + Duration::from_secs(2);
    while generator.sent() == 0 && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(5));
    }

    assert!(generator.sent() > 0);
    generator.stop();
}

#[test]
fn stop_returns_quickly_even_at_a_low_rate() {
    let bus = VirtualBus::new();
    let _receiver = open_node(&bus);
    let generator = Generator::spawn(Box::new(open_node(&bus)), 1).unwrap();
    thread::sleep(Duration::from_millis(50));

    let started = Instant::now();
    generator.stop();

    assert!(started.elapsed() < Duration::from_millis(200));
}
