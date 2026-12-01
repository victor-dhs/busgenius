//! Tests for the acquisition thread.

use std::collections::VecDeque;
use std::thread;
use std::time::{Duration, Instant};

use busgenius_core::{CanFrame, CanId};
use busgenius_drivers::{
    BusState, BusStatus, CanInterface, Capabilities, ChannelConfig, DriverError, VirtualBus,
    VirtualInterface,
};
use busgenius_engine::{Acquisition, AcquisitionConfig, Generator, Tap, TimeOffset};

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

type Scripted = Result<Option<CanFrame>, DriverError>;

/// Interface that replays a script, then reports timeouts.
struct ScriptedInterface {
    script: VecDeque<Scripted>,
    state: BusState,
}

impl CanInterface for ScriptedInterface {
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
        match self.script.pop_front() {
            Some(item) => item,
            None => {
                thread::sleep(Duration::from_millis(1));
                Ok(None)
            }
        }
    }

    fn send(&mut self, _frame: &CanFrame) -> Result<(), DriverError> {
        Ok(())
    }

    fn status(&self) -> Result<BusStatus, DriverError> {
        Ok(BusStatus {
            state: self.state,
            tec: None,
            rec: None,
        })
    }
}

fn spawn_scripted(
    script: impl IntoIterator<Item = Scripted>,
    config: AcquisitionConfig,
) -> Acquisition {
    spawn_scripted_in_state(script, config, BusState::ErrorActive)
}

fn spawn_scripted_in_state(
    script: impl IntoIterator<Item = Scripted>,
    config: AcquisitionConfig,
    state: BusState,
) -> Acquisition {
    let interface = ScriptedInterface {
        script: script.into_iter().collect(),
        state,
    };
    Acquisition::spawn_with(Box::new(interface), config).unwrap()
}

fn frame_at(timestamp_us: u64) -> CanFrame {
    CanFrame::classic(CanId::standard(0x100).unwrap(), &[1])
        .unwrap()
        .with_timestamp_us(timestamp_us)
}

/// Waits (at most 2 s) until `count` frames are in the recent history and returns them.
fn wait_recent(acquisition: &Acquisition, count: usize) -> Vec<CanFrame> {
    let mut got = Vec::new();
    assert!(
        wait_for(Duration::from_secs(2), || {
            got = acquisition.recent(count);
            got.len() >= count
        }),
        "{:?}",
        acquisition.stats()
    );
    got
}

#[test]
fn first_frame_offset_maps_hardware_time_to_session_time() {
    let epoch = Instant::now();
    // Hardware clock with an arbitrary origin: 5 000 s, then +1 ms and +2 ms.
    let frames = [5_000_000_000u64, 5_000_001_000, 5_000_002_000].map(|t| Ok(Some(frame_at(t))));
    let acq = spawn_scripted(
        frames,
        AcquisitionConfig {
            time_offset: TimeOffset::FromFirstFrame { epoch },
            ..AcquisitionConfig::default()
        },
    );
    let got = wait_recent(&acq, 3);
    let first = got[0].timestamp_us();
    assert!(first <= epoch.elapsed().as_micros() as u64, "{first}");
    assert_eq!(got[1].timestamp_us() - first, 1_000);
    assert_eq!(got[2].timestamp_us() - first, 2_000);
}

#[test]
fn overruns_are_counted_separately_without_pausing() {
    let script = [
        Err(DriverError::Overrun),
        Err(DriverError::Overrun),
        Ok(Some(frame_at(1))),
        Err(DriverError::TxFull),
    ];
    let acq = spawn_scripted(script, AcquisitionConfig::default());
    assert!(
        wait_for(Duration::from_secs(2), || {
            let stats = acq.stats();
            stats.frames_rx == 1 && stats.errors == 1
        }),
        "{:?}",
        acq.stats()
    );
    let stats = acq.stats();
    assert_eq!(stats.driver_overruns, 2);
    assert_eq!(stats.errors, 1);
}

#[test]
fn default_time_offset_is_fixed_zero() {
    assert_eq!(
        AcquisitionConfig::default().time_offset,
        TimeOffset::Fixed(0)
    );
}

#[test]
fn a_disconnected_interface_ends_the_acquisition() {
    let acq = spawn_scripted(
        [Ok(Some(frame_at(1))), Err(DriverError::Disconnected)],
        AcquisitionConfig::default(),
    );
    assert!(
        wait_for(Duration::from_secs(2), || acq.is_finished()),
        "{:?}",
        acq.stats()
    );
    assert_eq!(acq.stop().frames_rx, 1);
}

#[test]
fn a_running_acquisition_is_not_finished() {
    let acq = spawn_scripted([], AcquisitionConfig::default());
    thread::sleep(Duration::from_millis(50));
    assert!(!acq.is_finished());
    acq.stop();
}

#[test]
fn bus_state_is_published_in_the_stats() {
    let acq = spawn_scripted_in_state([], AcquisitionConfig::default(), BusState::ErrorPassive);
    assert!(
        wait_for(Duration::from_secs(2), || acq.stats().bus_state
            == Some(BusState::ErrorPassive)),
        "{:?}",
        acq.stats()
    );
}

/// Interface that returns a frame on every call, forever.
struct Endless;

impl CanInterface for Endless {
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
        Ok(Some(frame_at(1)))
    }
    fn send(&mut self, _frame: &CanFrame) -> Result<(), DriverError> {
        Ok(())
    }
    fn status(&self) -> Result<BusStatus, DriverError> {
        Ok(BusStatus {
            state: BusState::ErrorActive,
            tec: None,
            rec: None,
        })
    }
}

#[test]
fn stop_returns_the_final_counters() {
    let acq = Acquisition::spawn(Box::new(Endless)).unwrap();
    let (tap, batches) = busgenius_engine::Tap::bounded(1_000_000);
    acq.subscribe(&tap);
    drop(tap);
    thread::sleep(Duration::from_millis(50));

    let stats = acq.stop();

    // The final batch ends exactly at the last frame counted.
    let last = batches.iter().last().expect("a final batch");
    assert!(stats.frames_rx > 0);
    assert_eq!(
        stats.frames_rx,
        last.first_frame_index + last.frames.len() as u64
    );
}

#[test]
fn spawn_subscribed_delivers_frames_emitted_at_startup() {
    // The thread may emit its batch and end before `spawn_subscribed` returns: the tap
    // must be subscribed before the first read.
    for round in 0..50 {
        let (tap, batches) = Tap::bounded(16);
        let interface = ScriptedInterface {
            script: [frame_at(1), frame_at(2), frame_at(3)]
                .map(|f| Ok(Some(f)))
                .into_iter()
                .chain([Err(DriverError::Disconnected)])
                .collect(),
            state: BusState::ErrorActive,
        };
        let acquisition =
            Acquisition::spawn_subscribed(Box::new(interface), AcquisitionConfig::default(), &tap)
                .unwrap();
        drop(tap);
        let frames: usize = batches.iter().map(|batch| batch.frames.len()).sum();
        assert_eq!(frames, 3, "round {round}");
        assert!(wait_for(Duration::from_secs(2), || acquisition.is_finished()));
    }
}
