//! Tests for batch formation, fan-out to subscribers and the recent history.

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use busgenius_core::{CanFrame, CanId};
use busgenius_drivers::{CanInterface, ChannelConfig, VirtualBus, VirtualInterface};
use busgenius_engine::{Acquisition, AcquisitionConfig, Batch, Receiver, Tap, TimeOffset};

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

fn counter_frame(counter: u64) -> CanFrame {
    CanFrame::classic(CanId::standard(0x123).unwrap(), &counter.to_le_bytes()).unwrap()
}

fn counter_of(frame: &CanFrame) -> u64 {
    u64::from_le_bytes(frame.data().try_into().unwrap())
}

fn send_counters(sender: &mut VirtualInterface, count: u64) {
    for counter in 0..count {
        sender.send(&counter_frame(counter)).unwrap();
    }
}

fn spawn(bus: &VirtualBus, config: AcquisitionConfig) -> Acquisition {
    Acquisition::spawn_with(Box::new(open_node(bus)), config).unwrap()
}

fn wait_for_frames(acquisition: &Acquisition, frames: u64) {
    assert!(
        wait_for(Duration::from_secs(5), || acquisition.stats().frames_rx
            == frames),
        "{:?}",
        acquisition.stats()
    );
}

/// Receives batches until the channel is disconnected (fails if it stays silent too long).
fn drain_until_disconnected(receiver: &Receiver<Batch>) -> Vec<Batch> {
    let mut batches = Vec::new();
    loop {
        match receiver.recv_timeout(Duration::from_secs(5)) {
            Ok(batch) => batches.push(batch),
            Err(error) => {
                assert!(error.is_disconnected(), "receiver timed out: {error:?}");
                return batches;
            }
        }
    }
}

fn frame_count(batches: &[Batch]) -> usize {
    batches.iter().map(|batch| batch.frames.len()).sum()
}

#[test]
fn default_config_matches_the_spec() {
    let config = AcquisitionConfig::default();

    assert_eq!(config.channel, 0);
    assert_eq!(config.batch_max_frames, 256);
    assert_eq!(config.batch_max_age, Duration::from_millis(10));
    assert_eq!(config.history_frames, 100_000);
    assert_eq!(
        config.timestamp_source,
        busgenius_core::TimestampSource::Hardware
    );
    assert_eq!(config.time_offset, TimeOffset::Fixed(0));
}

#[test]
fn full_batches_are_emitted_at_batch_max_frames() {
    let bus = VirtualBus::new();
    let acquisition = spawn(
        &bus,
        AcquisitionConfig {
            batch_max_frames: 100,
            // Only the size limit may emit a batch before the stop.
            batch_max_age: Duration::from_secs(3600),
            ..AcquisitionConfig::default()
        },
    );
    let (tap, receiver) = Tap::bounded(1_000);
    acquisition.subscribe(&tap);
    let mut sender = open_node(&bus);

    send_counters(&mut sender, 1_000);
    wait_for_frames(&acquisition, 1_000);
    acquisition.stop();
    drop(tap);
    let batches = drain_until_disconnected(&receiver);

    assert_eq!(batches.len(), 11);
    for (seq, batch) in batches[..10].iter().enumerate() {
        assert_eq!(batch.seq, seq as u64);
        assert_eq!(batch.first_frame_index, seq as u64 * 100);
        assert_eq!(batch.frames.len(), 100);
    }
    // The final batch, emitted at stop, is empty.
    assert_eq!(batches[10].seq, 10);
    assert_eq!(batches[10].first_frame_index, 1_000);
    assert_eq!(batches[10].frames.len(), 0);
}

#[test]
fn partial_batch_is_emitted_after_batch_max_age() {
    let bus = VirtualBus::new();
    let acquisition = spawn(&bus, AcquisitionConfig::default());
    let (tap, receiver) = Tap::bounded(16);
    acquisition.subscribe(&tap);
    let mut sender = open_node(&bus);

    send_counters(&mut sender, 3);
    let started = Instant::now();
    let batch = receiver.recv_timeout(Duration::from_secs(2)).unwrap();

    assert_eq!(batch.frames.len(), 3);
    assert_eq!(batch.first_frame_index, 0);
    // Generous bound: the spec targets about 20 ms.
    assert!(started.elapsed() < Duration::from_secs(1));
}

#[test]
fn final_batch_is_emitted_on_stop_even_when_empty() {
    let bus = VirtualBus::new();
    let acquisition = spawn(&bus, AcquisitionConfig::default());
    let (tap, receiver) = Tap::bounded(16);
    acquisition.subscribe(&tap);
    let mut sender = open_node(&bus);

    send_counters(&mut sender, 5);
    let mut batches = Vec::new();
    assert!(wait_for(Duration::from_secs(5), || {
        batches.extend(receiver.try_iter());
        frame_count(&batches) == 5
    }));
    acquisition.stop();
    drop(tap);
    batches.extend(drain_until_disconnected(&receiver));

    assert_eq!(frame_count(&batches), 5);
    let last = batches.last().unwrap();
    assert!(last.frames.is_empty());
    assert_eq!(last.first_frame_index + last.frames.len() as u64, 5);
    assert_eq!(last.seq, batches.len() as u64 - 1);
}

#[test]
fn final_batch_carries_the_pending_frames() {
    let bus = VirtualBus::new();
    let acquisition = spawn(
        &bus,
        AcquisitionConfig {
            batch_max_age: Duration::from_secs(3_600),
            ..AcquisitionConfig::default()
        },
    );
    let (tap, receiver) = Tap::bounded(16);
    acquisition.subscribe(&tap);
    let mut sender = open_node(&bus);

    send_counters(&mut sender, 5);
    wait_for_frames(&acquisition, 5);
    acquisition.stop();
    drop(tap);
    let batches = drain_until_disconnected(&receiver);

    assert_eq!(batches.len(), 1);
    assert_eq!(batches[0].frames.len(), 5);
    assert_eq!(batches[0].first_frame_index, 0);
}

#[test]
fn every_subscriber_gets_the_same_batches() {
    let bus = VirtualBus::new();
    let acquisition = spawn(&bus, AcquisitionConfig::default());
    let (first_tap, first) = Tap::bounded(1_000);
    let (second_tap, second) = Tap::bounded(1_000);
    acquisition.subscribe(&first_tap);
    acquisition.subscribe(&second_tap);
    let mut sender = open_node(&bus);

    send_counters(&mut sender, 2_000);
    wait_for_frames(&acquisition, 2_000);
    acquisition.stop();
    drop((first_tap, second_tap));
    let first = drain_until_disconnected(&first);
    let second = drain_until_disconnected(&second);

    assert_eq!(first.len(), second.len());
    assert_eq!(frame_count(&first), 2_000);
    for (a, b) in first.iter().zip(&second) {
        assert_eq!(a.seq, b.seq);
        assert_eq!(a.first_frame_index, b.first_frame_index);
        assert!(Arc::ptr_eq(&a.frames, &b.frames));
    }
}

#[test]
fn slow_subscriber_loses_counted_frames_without_slowing_others() {
    let bus = VirtualBus::new();
    let acquisition = spawn(
        &bus,
        AcquisitionConfig {
            channel: 3,
            ..AcquisitionConfig::default()
        },
    );
    let (slow_tap, slow) = Tap::bounded(1);
    let (fast_tap, fast) = Tap::bounded(10_000);
    acquisition.subscribe(&slow_tap);
    acquisition.subscribe(&fast_tap);
    let mut sender = open_node(&bus);

    send_counters(&mut sender, 10_000);
    wait_for_frames(&acquisition, 10_000);
    acquisition.stop();
    let slow_losses = slow_tap.losses();
    let fast_losses = fast_tap.losses();
    drop((slow_tap, fast_tap));
    let fast = drain_until_disconnected(&fast);
    let slow = drain_until_disconnected(&slow);

    assert_eq!(frame_count(&fast), 10_000);
    assert_eq!(fast_losses.total(), 0);
    assert_eq!(
        slow_losses.lost(3),
        10_000 - frame_count(&slow) as u64,
        "{} frames left in the slow queue",
        frame_count(&slow)
    );
    assert!(slow_losses.lost(3) > 0);
    assert_eq!(slow_losses.lost(0), 0);
    assert_eq!(slow_losses.total(), slow_losses.lost(3));
}

#[test]
fn dropped_subscriber_is_removed() {
    let bus = VirtualBus::new();
    let acquisition = spawn(&bus, AcquisitionConfig::default());
    let (tap, receiver) = Tap::bounded(1);
    acquisition.subscribe(&tap);
    drop(receiver);
    let mut sender = open_node(&bus);

    send_counters(&mut sender, 2_000);
    wait_for_frames(&acquisition, 2_000);
    assert!(wait_for(Duration::from_secs(5), || acquisition
        .stats()
        .batches
        > 0));

    assert_eq!(acquisition.stats().errors, 0);
    assert_eq!(tap.losses().total(), 0);
}

#[test]
fn subscriber_added_while_running_receives_later_batches() {
    let bus = VirtualBus::new();
    let acquisition = spawn(&bus, AcquisitionConfig::default());
    let mut sender = open_node(&bus);
    send_counters(&mut sender, 10);
    wait_for_frames(&acquisition, 10);
    assert!(wait_for(Duration::from_secs(5), || acquisition
        .stats()
        .batches
        > 0));

    let (tap, receiver) = Tap::bounded(16);
    acquisition.subscribe(&tap);
    sender.send(&counter_frame(10)).unwrap();
    let batch = receiver.recv_timeout(Duration::from_secs(2)).unwrap();

    assert_eq!(batch.first_frame_index, 10);
    assert_eq!(counter_of(&batch.frames[0]), 10);
}

#[test]
fn channel_and_time_offset_are_applied() {
    let epoch = Instant::now().checked_sub(Duration::from_secs(10)).unwrap();
    let bus = VirtualBus::with_epoch(epoch);
    let mut witness = open_node(&bus);
    let shifted = spawn(
        &bus,
        AcquisitionConfig {
            channel: 7,
            time_offset: TimeOffset::Fixed(-1_000),
            ..AcquisitionConfig::default()
        },
    );
    let clamped = spawn(
        &bus,
        AcquisitionConfig {
            time_offset: TimeOffset::Fixed(i64::MIN),
            ..AcquisitionConfig::default()
        },
    );
    let (shifted_tap, shifted_rx) = Tap::bounded(16);
    let (clamped_tap, clamped_rx) = Tap::bounded(16);
    shifted.subscribe(&shifted_tap);
    clamped.subscribe(&clamped_tap);
    let mut sender = open_node(&bus);

    sender.send(&counter_frame(0)).unwrap();
    let raw = witness.recv(Duration::from_secs(2)).unwrap().unwrap();
    let shifted_frame = shifted_rx
        .recv_timeout(Duration::from_secs(2))
        .unwrap()
        .frames[0];
    let clamped_frame = clamped_rx
        .recv_timeout(Duration::from_secs(2))
        .unwrap()
        .frames[0];

    assert!(raw.timestamp_us() >= 10_000_000);
    assert_eq!(shifted_frame.channel(), 7);
    assert_eq!(shifted_frame.timestamp_us(), raw.timestamp_us() - 1_000);
    assert_eq!(clamped_frame.channel(), 0);
    assert_eq!(clamped_frame.timestamp_us(), 0);
}

#[test]
fn large_positive_time_offset_saturates() {
    let bus = VirtualBus::new();
    let acquisition = spawn(
        &bus,
        AcquisitionConfig {
            time_offset: TimeOffset::Fixed(i64::MAX),
            ..AcquisitionConfig::default()
        },
    );
    let (tap, receiver) = Tap::bounded(16);
    acquisition.subscribe(&tap);
    let mut sender = open_node(&bus);

    sender.send(&counter_frame(0)).unwrap();
    let frame = receiver
        .recv_timeout(Duration::from_secs(2))
        .unwrap()
        .frames[0];

    // i64::MAX plus a few microseconds still fits in u64.
    assert!(frame.timestamp_us() >= i64::MAX.unsigned_abs());
}

#[test]
fn recent_returns_the_latest_frames_in_order() {
    let bus = VirtualBus::new();
    let acquisition = spawn(
        &bus,
        AcquisitionConfig {
            history_frames: 1_000,
            ..AcquisitionConfig::default()
        },
    );
    let mut sender = open_node(&bus);

    send_counters(&mut sender, 5_000);
    assert!(wait_for(Duration::from_secs(5), || acquisition
        .recent(1)
        .first()
        .map(counter_of)
        == Some(4_999)));

    let latest: Vec<u64> = acquisition.recent(10).iter().map(counter_of).collect();
    assert_eq!(latest, (4_990..5_000).collect::<Vec<_>>());
    let all = acquisition.recent(1_000_000);
    assert!(all.len() <= 1_000 + AcquisitionConfig::default().batch_max_frames);
    assert!(!all.is_empty());
    let counters: Vec<u64> = all.iter().map(counter_of).collect();
    assert!(counters.windows(2).all(|pair| pair[1] == pair[0] + 1));
    assert_eq!(counters.last(), Some(&4_999));
}

#[test]
fn stats_count_emitted_batches() {
    let bus = VirtualBus::new();
    let acquisition = spawn(
        &bus,
        AcquisitionConfig {
            batch_max_frames: 10,
            ..AcquisitionConfig::default()
        },
    );
    let mut sender = open_node(&bus);

    send_counters(&mut sender, 100);
    wait_for_frames(&acquisition, 100);

    assert!(wait_for(Duration::from_secs(5), || acquisition
        .recent(1_000)
        .len()
        == 100));
    assert!(acquisition.stats().batches >= 10);
    assert_eq!(acquisition.config().batch_max_frames, 10);
}

#[test]
fn receiver_disconnects_when_all_acquisitions_stop() {
    let bus = VirtualBus::new();
    let first = spawn(&bus, AcquisitionConfig::default());
    let second = spawn(
        &bus,
        AcquisitionConfig {
            channel: 1,
            ..AcquisitionConfig::default()
        },
    );
    let (tap, receiver) = Tap::bounded(1_000);
    first.subscribe(&tap);
    second.subscribe(&tap);
    drop(tap);
    let mut sender = open_node(&bus);

    send_counters(&mut sender, 10);
    wait_for_frames(&first, 10);
    wait_for_frames(&second, 10);
    first.stop();
    let mut batches: Vec<Batch> = receiver.try_iter().collect();
    // The second acquisition still holds a sender.
    match receiver.recv_timeout(Duration::from_millis(50)) {
        Ok(batch) => batches.push(batch),
        Err(error) => assert!(error.is_timeout(), "disconnected too early"),
    }
    second.stop();
    batches.extend(drain_until_disconnected(&receiver));

    assert_eq!(frame_count(&batches), 20);
    let channels: Vec<u8> = batches.iter().map(|batch| batch.channel).collect();
    assert!(channels.contains(&0) && channels.contains(&1));
}
