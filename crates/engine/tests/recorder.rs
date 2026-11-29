//! Tests for the recorder: file content, gap markers and termination.

use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use busgenius_core::{CanFrame, CanId, TimestampSource};
use busgenius_drivers::{CanInterface, ChannelConfig, VirtualBus, VirtualInterface};
use busgenius_engine::{Acquisition, AcquisitionConfig, Recorder, Tap};
use busgenius_logio::{ChannelInfo, LogEvent, LogHeader, LogReader, LogWriter};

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

fn header(channels: &[u8]) -> LogHeader {
    LogHeader {
        start_unix_us: 0,
        channels: channels
            .iter()
            .map(|&channel| ChannelInfo {
                channel,
                bitrate: 500_000,
                data_bitrate: 0,
                timestamp_source: TimestampSource::Hardware,
                name: format!("virtual:{channel}"),
            })
            .collect(),
    }
}

fn writer(path: &Path, channels: &[u8]) -> LogWriter {
    LogWriter::create(path, &header(channels)).unwrap()
}

fn send_counters(sender: &mut VirtualInterface, count: u64) {
    for counter in 0..count {
        let frame =
            CanFrame::classic(CanId::standard(0x123).unwrap(), &counter.to_le_bytes()).unwrap();
        sender.send(&frame).unwrap();
    }
}

fn spawn_acquisition(bus: &VirtualBus, channel: u8, batch_max_frames: usize) -> Acquisition {
    let config = AcquisitionConfig {
        channel,
        batch_max_frames,
        ..AcquisitionConfig::default()
    };
    Acquisition::spawn_with(Box::new(open_node(bus)), config).unwrap()
}

#[test]
fn records_two_channels_into_a_readable_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("two.bglog");
    let (tap, receiver) = Tap::bounded(1024);
    let bus0 = VirtualBus::new();
    let bus1 = VirtualBus::new();
    let acquisition0 = spawn_acquisition(&bus0, 0, 256);
    let acquisition1 = spawn_acquisition(&bus1, 1, 256);
    acquisition0.subscribe(&tap);
    acquisition1.subscribe(&tap);
    let losses = tap.losses();
    drop(tap);
    let recorder = Recorder::spawn(writer(&path, &[0, 1]), receiver).unwrap();

    let mut sender0 = open_node(&bus0);
    let mut sender1 = open_node(&bus1);
    send_counters(&mut sender0, 2_000);
    send_counters(&mut sender1, 2_000);
    assert!(wait_for(Duration::from_secs(5), || {
        acquisition0.stats().frames_rx == 2_000 && acquisition1.stats().frames_rx == 2_000
    }));
    acquisition0.stop();
    acquisition1.stop();
    let summary = recorder.stop().unwrap();

    assert_eq!(summary.channels[&0].frames_written, 2_000);
    assert_eq!(summary.channels[&1].frames_written, 2_000);
    assert_eq!(summary.channels[&0].frames_lost, 0);
    assert_eq!(summary.channels[&1].frames_lost, 0);
    assert_eq!(losses.total(), 0);
    assert!(summary.bytes > 0);
    let reader = LogReader::open(&path).unwrap();
    for channel in [0, 1] {
        let count = reader
            .frames()
            .filter(|frame| frame.as_ref().unwrap().channel() == channel)
            .count();
        assert_eq!(count, 2_000);
    }
    assert_eq!(reader.total_lost(), 0);
}

#[test]
fn lost_batches_become_gap_markers_that_add_up() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("gaps.bglog");
    let (tap, receiver) = Tap::bounded(1);
    let bus = VirtualBus::new();
    let acquisition = spawn_acquisition(&bus, 0, 10);
    acquisition.subscribe(&tap);
    let losses = tap.losses();
    drop(tap);

    let mut sender = open_node(&bus);
    send_counters(&mut sender, 5_000);
    assert!(wait_for(Duration::from_secs(5), || {
        acquisition.stats().frames_rx == 5_000
    }));
    // Started late, so that the queue overflowed; the final batch is still waiting to be
    // received because the acquisition blocks up to 1 s sending it.
    let recorder = Recorder::spawn(writer(&path, &[0]), receiver).unwrap();
    acquisition.stop();
    let summary = recorder.stop().unwrap();

    let channel = summary.channels[&0];
    assert!(channel.frames_lost > 0);
    assert_eq!(channel.frames_written + channel.frames_lost, 5_000);
    assert_eq!(channel.frames_lost, losses.lost(0));
    let reader = LogReader::open(&path).unwrap();
    let gap_sum: u64 = reader
        .events()
        .map(|event| match event.unwrap() {
            LogEvent::Gap { lost, .. } => u64::from(lost),
            LogEvent::Frame(_) => 0,
        })
        .sum();
    assert_eq!(gap_sum, channel.frames_lost);
    assert_eq!(reader.total_lost(), channel.frames_lost);
    assert_eq!(reader.total_frames(), channel.frames_written);
}

#[test]
fn recorder_ends_when_sources_disconnect() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("end.bglog");
    let (tap, receiver) = Tap::bounded(64);
    let bus = VirtualBus::new();
    let acquisition = spawn_acquisition(&bus, 0, 256);
    acquisition.subscribe(&tap);
    drop(tap);
    let recorder = Recorder::spawn(writer(&path, &[0]), receiver).unwrap();
    let mut sender = open_node(&bus);
    send_counters(&mut sender, 100);
    assert!(wait_for(Duration::from_secs(5), || {
        acquisition.stats().frames_rx == 100
    }));
    acquisition.stop();

    // The thread ends by itself, without `stop` being requested.
    assert!(wait_for(Duration::from_secs(2), || recorder.is_finished()));
    let summary = recorder.stop().unwrap();

    assert_eq!(summary.channels[&0].frames_written, 100);
}

#[test]
fn recorder_is_not_finished_while_a_source_is_alive() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("alive.bglog");
    let (tap, receiver) = Tap::bounded(64);
    let bus = VirtualBus::new();
    let acquisition = spawn_acquisition(&bus, 0, 256);
    acquisition.subscribe(&tap);
    drop(tap);
    let recorder = Recorder::spawn(writer(&path, &[0]), receiver).unwrap();

    thread::sleep(Duration::from_millis(300));

    assert!(!recorder.is_finished());
    acquisition.stop();
    assert!(recorder.stop().is_ok());
}

#[test]
fn frames_written_is_readable_while_recording() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("live.bglog");
    let (tap, receiver) = Tap::bounded(64);
    let bus = VirtualBus::new();
    let acquisition = spawn_acquisition(&bus, 0, 256);
    acquisition.subscribe(&tap);
    drop(tap);
    let recorder = Recorder::spawn(writer(&path, &[0]), receiver).unwrap();
    let mut sender = open_node(&bus);
    send_counters(&mut sender, 300);

    assert!(wait_for(Duration::from_secs(5), || recorder
        .frames_written()
        == 300));
    acquisition.stop();
    assert_eq!(recorder.stop().unwrap().channels[&0].frames_written, 300);
}
