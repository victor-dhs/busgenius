//! Tests for the demo frame generator.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use busgenius_core::CanFrame;
use busgenius_drivers::{
    BusState, BusStatus, CanInterface, Capabilities, ChannelConfig, DriverError, VirtualBus,
    VirtualInterface,
};
use busgenius_engine::{Acquisition, Generator};

type Accepted = Arc<Mutex<Vec<CanFrame>>>;

fn status() -> Result<BusStatus, DriverError> {
    Ok(BusStatus {
        state: BusState::ErrorActive,
        tec: None,
        rec: None,
    })
}

/// Answers `TxFull` on every other call and records the frames it accepts.
struct FlakyInterface {
    accepted: Accepted,
    calls: u64,
}

impl FlakyInterface {
    fn new() -> (Self, Accepted) {
        let accepted = Accepted::default();
        let iface = Self {
            accepted: Arc::clone(&accepted),
            calls: 0,
        };
        (iface, accepted)
    }
}

impl CanInterface for FlakyInterface {
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }
    fn open(&mut self, _config: &ChannelConfig) -> Result<(), DriverError> {
        Ok(())
    }
    fn close(&mut self) -> Result<(), DriverError> {
        Ok(())
    }
    fn recv(&mut self, _timeout: Duration) -> Result<Option<CanFrame>, DriverError> {
        Ok(None)
    }
    fn send(&mut self, frame: &CanFrame) -> Result<(), DriverError> {
        self.calls += 1;
        if self.calls % 2 == 1 {
            return Err(DriverError::TxFull);
        }
        self.accepted
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(*frame);
        Ok(())
    }
    fn status(&self) -> Result<BusStatus, DriverError> {
        status()
    }
}

/// Accepts a fixed number of sends, then fails with `Disconnected`.
struct FailingInterface {
    remaining: u64,
}

impl FailingInterface {
    fn after(accepted: u64) -> Self {
        Self {
            remaining: accepted,
        }
    }
}

impl CanInterface for FailingInterface {
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }
    fn open(&mut self, _config: &ChannelConfig) -> Result<(), DriverError> {
        Ok(())
    }
    fn close(&mut self) -> Result<(), DriverError> {
        Ok(())
    }
    fn recv(&mut self, _timeout: Duration) -> Result<Option<CanFrame>, DriverError> {
        Ok(None)
    }
    fn send(&mut self, _frame: &CanFrame) -> Result<(), DriverError> {
        if self.remaining == 0 {
            return Err(DriverError::Disconnected);
        }
        self.remaining -= 1;
        Ok(())
    }
    fn status(&self) -> Result<BusStatus, DriverError> {
        status()
    }
}

fn wait_for(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !condition() {
        assert!(Instant::now() < deadline, "condition not met in time");
        thread::sleep(Duration::from_millis(1));
    }
}

fn counter_of(frame: &CanFrame) -> u64 {
    u64::from_le_bytes(frame.data().try_into().unwrap())
}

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
    let sent = generator.stop().sent;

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

#[test]
fn tx_full_is_retried_without_skipping_a_counter() {
    let (iface, accepted) = FlakyInterface::new();
    let generator = Generator::spawn(Box::new(iface), 0).unwrap();
    wait_for(|| accepted.lock().unwrap().len() >= 100);
    let summary = generator.stop();
    let frames = accepted.lock().unwrap();
    for (n, frame) in frames.iter().enumerate() {
        assert_eq!(counter_of(frame), n as u64);
    }
    assert_eq!(summary.sent, frames.len() as u64);
    assert_eq!(summary.failure, None);
}

#[test]
fn other_send_errors_stop_the_generator_and_are_reported() {
    let generator = Generator::spawn(Box::new(FailingInterface::after(9)), 0).unwrap();
    wait_for(|| generator.failure().is_some());
    let summary = generator.stop();
    assert_eq!(summary.sent, 9);
    assert_eq!(summary.failure, Some(DriverError::Disconnected));
}

#[test]
fn rate_zero_sends_as_fast_as_possible() {
    let bus = VirtualBus::new();
    let _receiver = open_node(&bus);
    let generator = Generator::spawn(Box::new(open_node(&bus)), 0).unwrap();
    thread::sleep(Duration::from_millis(200));
    let summary = generator.stop();
    assert!(summary.sent > 1_000, "only {} frames sent", summary.sent);
    assert_eq!(summary.failure, None);
}

/// Accepts every frame and counts the calls to `close`.
struct CloseCounting {
    closes: Arc<AtomicU32>,
}

impl CanInterface for CloseCounting {
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }
    fn open(&mut self, _config: &ChannelConfig) -> Result<(), DriverError> {
        Ok(())
    }
    fn close(&mut self) -> Result<(), DriverError> {
        self.closes.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
    fn recv(&mut self, _timeout: Duration) -> Result<Option<CanFrame>, DriverError> {
        Ok(None)
    }
    fn send(&mut self, _frame: &CanFrame) -> Result<(), DriverError> {
        Ok(())
    }
    fn status(&self) -> Result<BusStatus, DriverError> {
        status()
    }
}

#[test]
fn halt_stops_sending_but_leaves_the_interface_open() {
    let closes = Arc::new(AtomicU32::new(0));
    let iface = CloseCounting {
        closes: Arc::clone(&closes),
    };
    let generator = Generator::spawn(Box::new(iface), 1_000).unwrap();
    wait_for(|| generator.sent() > 0);

    let (summary, mut interface) = generator.halt();

    assert!(summary.sent > 0);
    assert_eq!(summary.failure, None);
    assert_eq!(closes.load(Ordering::Relaxed), 0);
    interface.close().unwrap();
    assert_eq!(closes.load(Ordering::Relaxed), 1);
}

#[test]
fn halt_after_a_failure_still_returns_the_interface() {
    let generator = Generator::spawn(Box::new(FailingInterface::after(3)), 0).unwrap();
    wait_for(|| generator.failure().is_some());
    let (summary, _interface) = generator.halt();
    assert_eq!(summary.sent, 3);
    assert_eq!(summary.failure, Some(DriverError::Disconnected));
}

#[test]
fn stop_closes_the_interface() {
    let closes = Arc::new(AtomicU32::new(0));
    let iface = CloseCounting {
        closes: Arc::clone(&closes),
    };
    let generator = Generator::spawn(Box::new(iface), 1_000).unwrap();
    generator.stop();
    assert_eq!(closes.load(Ordering::Relaxed), 1);
}
