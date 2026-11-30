//! Load test: two channels at 9 000 frames/s each are recorded without losing a frame.

use std::thread;
use std::time::{Duration, Instant};

use busgenius_core::TimestampSource;
use busgenius_drivers::{CanInterface, ChannelConfig, VirtualBus};
use busgenius_engine::{Acquisition, AcquisitionConfig, Generator, Recorder, Tap};
use busgenius_logio::{ChannelInfo, LogHeader, LogReader, LogWriter};

const RATE_HZ: u32 = 9_000;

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

fn open_node(bus: &VirtualBus) -> Box<dyn CanInterface> {
    let mut node = bus.connect();
    node.open(&ChannelConfig::default()).unwrap();
    Box::new(node)
}

#[test]
fn two_channels_at_9000_fps_are_recorded_without_loss() {
    let secs: u64 = std::env::var("BUSGENIUS_LOAD_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(10);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("load.bglog");
    let header = LogHeader {
        start_unix_us: 0,
        channels: [0u8, 1]
            .iter()
            .map(|&channel| ChannelInfo {
                channel,
                bitrate: 500_000,
                data_bitrate: 0,
                timestamp_source: TimestampSource::Hardware,
                name: format!("virtual:{channel}"),
            })
            .collect(),
    };

    let epoch = Instant::now();
    let bus0 = VirtualBus::with_epoch(epoch);
    let bus1 = VirtualBus::with_epoch(epoch);
    let (tap, receiver) = Tap::bounded(400);
    let acquisitions: Vec<Acquisition> = [(&bus0, 0u8), (&bus1, 1u8)]
        .into_iter()
        .map(|(bus, channel)| {
            let config = AcquisitionConfig {
                channel,
                ..AcquisitionConfig::default()
            };
            let acquisition = Acquisition::spawn_with(open_node(bus), config).unwrap();
            acquisition.subscribe(&tap);
            acquisition
        })
        .collect();
    let losses = tap.losses();
    drop(tap);
    let recorder = Recorder::spawn(LogWriter::create(&path, &header).unwrap(), receiver).unwrap();

    let generators = [
        Generator::spawn(open_node(&bus0), RATE_HZ).unwrap(),
        Generator::spawn(open_node(&bus1), RATE_HZ).unwrap(),
    ];
    thread::sleep(Duration::from_secs(secs));
    let sent: Vec<u64> = generators
        .into_iter()
        .map(|generator| generator.stop().sent)
        .collect();

    assert!(
        wait_for(Duration::from_secs(5), || {
            acquisitions
                .iter()
                .zip(&sent)
                .all(|(acquisition, &n)| acquisition.stats().frames_rx == n)
        }),
        "acquisitions did not receive every sent frame (sent: {sent:?})"
    );
    for acquisition in acquisitions {
        acquisition.stop();
    }
    recorder.stop().unwrap();

    let minimum = RATE_HZ as u64 * secs * 9 / 10;
    for (channel, &n) in sent.iter().enumerate() {
        assert!(n >= minimum, "channel {channel} sent {n} < {minimum}");
    }
    let reader = LogReader::open(&path).unwrap();
    let mut counters: [Vec<u64>; 2] = [Vec::new(), Vec::new()];
    for frame in reader.frames() {
        let frame = frame.unwrap();
        let bytes: [u8; 8] = frame.data().try_into().unwrap();
        counters[usize::from(frame.channel())].push(u64::from_le_bytes(bytes));
    }
    for (channel, recorded) in counters.iter().enumerate() {
        assert!(
            recorded.iter().copied().eq(0..sent[channel]),
            "channel {channel}: recorded {} frames, expected counters 0..{}",
            recorded.len(),
            sent[channel]
        );
    }
    assert_eq!(reader.total_lost(), 0);
    assert_eq!(losses.total(), 0);
}
