//! Dedicated acquisition thread: reads an interface, groups frames into batches, fans
//! them out to subscribers and keeps a recent history (spec §5.1).

use std::io;
use std::mem;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use busgenius_core::{CanFrame, TimestampSource};
use busgenius_drivers::{BusState, CanInterface, DriverError};

use crate::batch::Batch;
use crate::history::{self, History};
use crate::tap::{Delivery, Tap};

const RECV_TIMEOUT: Duration = Duration::from_millis(10);
/// Shortest timeout handed to the driver: a zero timeout means a non-blocking poll.
const MIN_RECV_TIMEOUT: Duration = Duration::from_millis(1);
/// Shortest delay between two controller state polls.
const STATUS_POLL_INTERVAL: Duration = Duration::from_millis(200);
const RATE_WINDOW: Duration = Duration::from_secs(1);
/// Longest wait for a subscriber to accept the final batch at stop.
const FINAL_SEND_TIMEOUT: Duration = Duration::from_secs(1);

/// How driver timestamps are converted to the session time base.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeOffset {
    /// Microseconds added to every driver timestamp, saturating to `[0, u64::MAX]`.
    Fixed(i64),
    /// Offset estimated once, when the first frame is received: the microseconds elapsed
    /// since `epoch` minus the frame's hardware timestamp. Clock drift is not corrected.
    FromFirstFrame {
        /// Session t0.
        epoch: Instant,
    },
}

impl Default for TimeOffset {
    fn default() -> Self {
        Self::Fixed(0)
    }
}

/// Settings of an [`Acquisition`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcquisitionConfig {
    /// Channel number applied to every received frame.
    pub channel: u8,
    /// A batch is emitted as soon as it holds this many frames (at least 1).
    pub batch_max_frames: usize,
    /// A non-empty batch is emitted once its first frame is this old.
    pub batch_max_age: Duration,
    /// Frames kept for [`Acquisition::recent`].
    pub history_frames: usize,
    /// Quality of the interface's time base, carried to the recording.
    pub timestamp_source: TimestampSource,
    /// Conversion of driver timestamps to the session t0.
    pub time_offset: TimeOffset,
}

impl Default for AcquisitionConfig {
    fn default() -> Self {
        Self {
            channel: 0,
            batch_max_frames: 256,
            batch_max_age: Duration::from_millis(10),
            history_frames: 100_000,
            timestamp_source: TimestampSource::Hardware,
            time_offset: TimeOffset::default(),
        }
    }
}

/// Snapshot of the acquisition counters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcquisitionStats {
    /// Frames received since the start.
    pub frames_rx: u64,
    /// Frames per second over the last complete one-second window.
    pub frames_per_sec: f64,
    /// Receive errors since the start.
    pub errors: u64,
    /// Driver overruns (frames lost inside the driver or controller) since the start.
    pub driver_overruns: u64,
    /// Batches emitted since the start.
    pub batches: u64,
    /// Last controller state read from the interface; `None` until the first successful
    /// poll.
    pub bus_state: Option<BusState>,
}

struct Counters {
    stop: AtomicBool,
    frames_rx: AtomicU64,
    errors: AtomicU64,
    driver_overruns: AtomicU64,
    batches: AtomicU64,
    /// `f64` stored as its bit pattern.
    frames_per_sec_bits: AtomicU64,
    /// `Option<BusState>` encoded by [`encode_bus_state`].
    bus_state: AtomicU8,
}

impl Default for Counters {
    fn default() -> Self {
        Self {
            stop: AtomicBool::new(false),
            frames_rx: AtomicU64::new(0),
            errors: AtomicU64::new(0),
            driver_overruns: AtomicU64::new(0),
            batches: AtomicU64::new(0),
            frames_per_sec_bits: AtomicU64::new(0),
            bus_state: AtomicU8::new(BUS_STATE_NONE),
        }
    }
}

/// Encoding of `None` in [`Counters::bus_state`].
const BUS_STATE_NONE: u8 = u8::MAX;

fn encode_bus_state(state: BusState) -> u8 {
    match state {
        BusState::ErrorActive => 0,
        BusState::ErrorPassive => 1,
        BusState::BusOff => 2,
        BusState::Closed => 3,
    }
}

fn decode_bus_state(value: u8) -> Option<BusState> {
    match value {
        0 => Some(BusState::ErrorActive),
        1 => Some(BusState::ErrorPassive),
        2 => Some(BusState::BusOff),
        3 => Some(BusState::Closed),
        _ => None,
    }
}

/// Subscribers of a running acquisition. Once `closed`, new taps are not kept, so the
/// acquisition never holds a sender beyond the life of its thread.
#[derive(Default)]
struct Subscribers {
    closed: bool,
    taps: Vec<Tap>,
}

/// State shared between the [`Acquisition`] handle and its thread.
struct Shared {
    counters: Counters,
    subscribers: Mutex<Subscribers>,
    history: Mutex<History>,
}

impl Shared {
    fn subscribers(&self) -> MutexGuard<'_, Subscribers> {
        self.subscribers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn history(&self) -> MutexGuard<'_, History> {
        self.history.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Reads an open [`CanInterface`] on a dedicated thread and distributes its frames in
/// [`Batch`]es to every subscribed [`Tap`].
///
/// The thread stops, emits a final batch and closes the interface on
/// [`Acquisition::stop`] or on drop. It also ends on its own when the interface reports
/// [`DriverError::Disconnected`] or [`DriverError::NotOpen`]; see
/// [`Acquisition::is_finished`].
pub struct Acquisition {
    config: AcquisitionConfig,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Acquisition {
    /// Starts reading `interface`, which must already be open, with the default
    /// [`AcquisitionConfig`].
    ///
    /// # Errors
    ///
    /// Returns an error if the operating system cannot create the thread.
    pub fn spawn(interface: Box<dyn CanInterface>) -> io::Result<Self> {
        Self::spawn_with(interface, AcquisitionConfig::default())
    }

    /// Starts reading `interface`, which must already be open, with `config`.
    ///
    /// # Errors
    ///
    /// Returns an error if the operating system cannot create the thread.
    pub fn spawn_with(
        interface: Box<dyn CanInterface>,
        config: AcquisitionConfig,
    ) -> io::Result<Self> {
        Self::spawn_inner(interface, config, Vec::new())
    }

    /// Starts reading `interface`, which must already be open, with `config`, and with
    /// `tap` already subscribed.
    ///
    /// Unlike [`Acquisition::spawn_with`] followed by [`Acquisition::subscribe`], no
    /// batch can be emitted before the subscription, even if the thread ends at once
    /// (interface disconnected right after its first frames).
    ///
    /// # Errors
    ///
    /// Returns an error if the operating system cannot create the thread.
    pub fn spawn_subscribed(
        interface: Box<dyn CanInterface>,
        config: AcquisitionConfig,
        tap: &Tap,
    ) -> io::Result<Self> {
        Self::spawn_inner(interface, config, vec![tap.clone()])
    }

    fn spawn_inner(
        interface: Box<dyn CanInterface>,
        config: AcquisitionConfig,
        taps: Vec<Tap>,
    ) -> io::Result<Self> {
        let shared = Arc::new(Shared {
            counters: Counters::default(),
            subscribers: Mutex::new(Subscribers {
                closed: false,
                taps,
            }),
            history: Mutex::new(History::new(config.history_frames)),
        });
        let thread_shared = Arc::clone(&shared);
        let thread = thread::Builder::new()
            .name("acq".into())
            .spawn(move || run(interface, config, &thread_shared))?;
        Ok(Self {
            config,
            shared,
            thread: Some(thread),
        })
    }

    /// Settings this acquisition was started with.
    #[must_use]
    pub fn config(&self) -> &AcquisitionConfig {
        &self.config
    }

    /// Sends every batch emitted from now on to `tap`.
    ///
    /// A tap may be subscribed to several acquisitions. Subscribing to an acquisition
    /// whose thread has ended has no effect.
    pub fn subscribe(&self, tap: &Tap) {
        let mut subscribers = self.shared.subscribers();
        if !subscribers.closed {
            subscribers.taps.push(tap.clone());
        }
    }

    /// The last `max_frames` frames emitted (at most), in reception order.
    #[must_use]
    pub fn recent(&self, max_frames: usize) -> Vec<CanFrame> {
        let batches = self.shared.history().newest_batches(max_frames);
        history::last_frames(&batches, max_frames)
    }

    /// Current counters.
    #[must_use]
    pub fn stats(&self) -> AcquisitionStats {
        let counters = &self.shared.counters;
        AcquisitionStats {
            frames_rx: counters.frames_rx.load(Ordering::Relaxed),
            frames_per_sec: f64::from_bits(counters.frames_per_sec_bits.load(Ordering::Relaxed)),
            errors: counters.errors.load(Ordering::Relaxed),
            driver_overruns: counters.driver_overruns.load(Ordering::Relaxed),
            batches: counters.batches.load(Ordering::Relaxed),
            bus_state: decode_bus_state(counters.bus_state.load(Ordering::Relaxed)),
        }
    }

    /// `true` once the thread has ended on its own, before [`Acquisition::stop`]: the
    /// interface was disconnected or is no longer open.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Stops the thread, waits for it to finish and returns the final counters, which
    /// include every frame of the final batch.
    ///
    /// May take up to one second per subscriber whose queue stays full, while the final
    /// batch is delivered.
    pub fn stop(mut self) -> AcquisitionStats {
        self.shutdown();
        self.stats()
    }

    fn shutdown(&mut self) {
        self.shared.counters.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Acquisition {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Batch being filled by the acquisition thread, with its emission bookkeeping.
struct Batcher<'a> {
    config: AcquisitionConfig,
    shared: &'a Shared,
    frames: Vec<CanFrame>,
    started: Instant,
    seq: u64,
    frames_emitted: u64,
    /// Microsecond offset, fixed at construction or estimated at the first frame.
    offset_us: Option<i64>,
}

impl<'a> Batcher<'a> {
    fn new(config: AcquisitionConfig, shared: &'a Shared) -> Self {
        Self {
            config,
            shared,
            frames: Vec::with_capacity(config.batch_max_frames.max(1)),
            started: Instant::now(),
            seq: 0,
            frames_emitted: 0,
            offset_us: match config.time_offset {
                TimeOffset::Fixed(offset_us) => Some(offset_us),
                TimeOffset::FromFirstFrame { .. } => None,
            },
        }
    }

    /// Timeout for the next `recv`, so that a pending batch leaves on time.
    fn recv_timeout(&self) -> Duration {
        if self.frames.is_empty() {
            RECV_TIMEOUT
        } else {
            clamp_recv_timeout(
                self.config
                    .batch_max_age
                    .saturating_sub(self.started.elapsed()),
            )
        }
    }

    fn push(&mut self, frame: CanFrame) {
        if self.frames.is_empty() {
            self.started = Instant::now();
        }
        let offset_us = match (self.offset_us, self.config.time_offset) {
            (Some(offset_us), _) => offset_us,
            (None, TimeOffset::FromFirstFrame { epoch }) => {
                let offset_us = estimate_offset(epoch.elapsed(), frame.timestamp_us());
                self.offset_us = Some(offset_us);
                offset_us
            }
            (None, TimeOffset::Fixed(offset_us)) => offset_us,
        };
        let timestamp_us = offset_timestamp(frame.timestamp_us(), offset_us);
        self.frames.push(
            frame
                .with_channel(self.config.channel)
                .with_timestamp_us(timestamp_us),
        );
        if self.frames.len() >= self.config.batch_max_frames.max(1) {
            self.emit();
        }
    }

    /// Emits the pending batch if it is old enough.
    fn emit_if_aged(&mut self) {
        if !self.frames.is_empty() && self.started.elapsed() >= self.config.batch_max_age {
            self.emit();
        }
    }

    /// Emits the pending batch to every subscriber without blocking.
    fn emit(&mut self) {
        let batch = self.take_batch();
        self.shared
            .subscribers()
            .taps
            .retain(|tap| tap.offer(&batch) == Delivery::Alive);
        self.shared.history().push(&batch);
    }

    /// Emits the last batch, even empty, with a bounded blocking send, then drops every
    /// subscriber so their receivers can see the disconnection.
    fn finish(mut self) {
        let batch = self.take_batch();
        let taps = {
            let mut subscribers = self.shared.subscribers();
            subscribers.closed = true;
            mem::take(&mut subscribers.taps)
        };
        self.shared.history().push(&batch);
        for tap in taps {
            tap.offer_blocking(&batch, FINAL_SEND_TIMEOUT);
        }
    }

    fn take_batch(&mut self) -> Batch {
        let frames: Arc<[CanFrame]> = Arc::from(self.frames.as_slice());
        self.frames.clear();
        let batch = Batch {
            seq: self.seq,
            channel: self.config.channel,
            first_frame_index: self.frames_emitted,
            frames,
        };
        self.seq += 1;
        self.frames_emitted += batch.frames.len() as u64;
        self.shared.counters.batches.fetch_add(1, Ordering::Relaxed);
        batch
    }
}

/// Limits the time left before a batch is due to `[MIN_RECV_TIMEOUT, RECV_TIMEOUT]`, so a
/// driver is never asked for a zero timeout (a non-blocking poll that would spin).
fn clamp_recv_timeout(remaining: Duration) -> Duration {
    remaining.clamp(MIN_RECV_TIMEOUT, RECV_TIMEOUT)
}

/// Offset mapping a hardware timestamp onto `elapsed` since the session t0, saturating.
fn estimate_offset(elapsed: Duration, hardware_timestamp_us: u64) -> i64 {
    let elapsed_us = i64::try_from(elapsed.as_micros()).unwrap_or(i64::MAX);
    let hardware_us = i64::try_from(hardware_timestamp_us).unwrap_or(i64::MAX);
    elapsed_us.saturating_sub(hardware_us)
}

/// Applies `offset_us` to a driver timestamp, saturating to `[0, u64::MAX]`.
fn offset_timestamp(timestamp_us: u64, offset_us: i64) -> u64 {
    if offset_us >= 0 {
        timestamp_us.saturating_add(offset_us.unsigned_abs())
    } else {
        timestamp_us.saturating_sub(offset_us.unsigned_abs())
    }
}

/// Publishes the controller state; a failed poll keeps the previous value.
fn poll_status(interface: &dyn CanInterface, counters: &Counters) {
    if let Ok(status) = interface.status() {
        counters
            .bus_state
            .store(encode_bus_state(status.state), Ordering::Relaxed);
    }
}

fn run(mut interface: Box<dyn CanInterface>, config: AcquisitionConfig, shared: &Shared) {
    let counters = &shared.counters;
    let mut batcher = Batcher::new(config, shared);
    let mut window_start = Instant::now();
    let mut window_frames: u32 = 0;
    let mut last_poll = Instant::now();
    poll_status(interface.as_ref(), counters);

    while !counters.stop.load(Ordering::Relaxed) {
        match interface.recv(batcher.recv_timeout()) {
            Ok(Some(frame)) => {
                counters.frames_rx.fetch_add(1, Ordering::Relaxed);
                window_frames = window_frames.saturating_add(1);
                batcher.push(frame);
            }
            Ok(None) => {}
            Err(DriverError::Disconnected | DriverError::NotOpen) => break,
            Err(DriverError::Overrun) => {
                counters.driver_overruns.fetch_add(1, Ordering::Relaxed);
            }
            Err(_) => {
                counters.errors.fetch_add(1, Ordering::Relaxed);
                // Avoid spinning at 100% CPU when the driver keeps failing immediately.
                thread::sleep(RECV_TIMEOUT);
            }
        }
        batcher.emit_if_aged();

        if last_poll.elapsed() >= STATUS_POLL_INTERVAL {
            poll_status(interface.as_ref(), counters);
            last_poll = Instant::now();
        }

        let elapsed = window_start.elapsed();
        if elapsed >= RATE_WINDOW {
            let rate = f64::from(window_frames) / elapsed.as_secs_f64();
            counters
                .frames_per_sec_bits
                .store(rate.to_bits(), Ordering::Relaxed);
            window_start = Instant::now();
            window_frames = 0;
        }
    }

    counters
        .frames_per_sec_bits
        .store(0.0_f64.to_bits(), Ordering::Relaxed);
    let _ = interface.close();
    batcher.finish();
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{clamp_recv_timeout, estimate_offset, offset_timestamp};

    #[test]
    fn recv_timeout_is_clamped_between_one_and_ten_milliseconds() {
        assert_eq!(clamp_recv_timeout(Duration::ZERO), Duration::from_millis(1));
        assert_eq!(
            clamp_recv_timeout(Duration::from_micros(300)),
            Duration::from_millis(1)
        );
        assert_eq!(
            clamp_recv_timeout(Duration::from_millis(4)),
            Duration::from_millis(4)
        );
        assert_eq!(
            clamp_recv_timeout(Duration::from_secs(3600)),
            Duration::from_millis(10)
        );
    }

    #[test]
    fn offset_saturates_at_both_ends() {
        assert_eq!(offset_timestamp(5_000, -1_000), 4_000);
        assert_eq!(offset_timestamp(5_000, 1_000), 6_000);
        assert_eq!(offset_timestamp(5_000, i64::MIN), 0);
        assert_eq!(offset_timestamp(u64::MAX - 1, i64::MAX), u64::MAX);
    }

    #[test]
    fn estimated_offset_saturates() {
        assert_eq!(estimate_offset(Duration::from_micros(10), 4), 6);
        assert_eq!(estimate_offset(Duration::from_micros(10), 25), -15);
        assert_eq!(estimate_offset(Duration::MAX, 0), i64::MAX);
        assert_eq!(estimate_offset(Duration::ZERO, u64::MAX), -i64::MAX);
    }
}
