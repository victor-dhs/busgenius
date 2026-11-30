//! Demo frame generator: transmits classic frames at a fixed rate.
//!
//! Frame `n` has identifier `n % 0x800` and the 8 little-endian bytes of `n` as payload.

use std::io;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use busgenius_core::{CanFrame, CanId};
use busgenius_drivers::{CanInterface, DriverError};

/// When the generator lags further than this behind schedule, it skips ahead
/// instead of bursting to catch up.
const MAX_LAG: Duration = Duration::from_millis(100);

/// How long the generator waits before retrying after the transmit queue was full.
///
/// On Windows `park_timeout` rounds up to the system timer, so the effective wait is
/// 1 to 15 ms rather than 200 µs. That is fine: the PCAN transmit queue is deep, and a
/// full queue means the bus is already saturated.
const TX_FULL_BACKOFF: Duration = Duration::from_micros(200);

#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    sent: AtomicU64,
    failure: Mutex<Option<DriverError>>,
}

/// Outcome of a stopped [`Generator`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratorSummary {
    /// Frames accepted by the interface.
    pub sent: u64,
    /// The send error that ended the generator, if it did not stop on request.
    pub failure: Option<DriverError>,
}

/// Transmits frames on an open [`CanInterface`] from a dedicated thread.
///
/// The thread stops, and closes the interface, on [`Generator::stop`] or on drop.
/// [`Generator::halt`] stops it but hands the interface back still open, so frames
/// already queued in the adapter can still reach the bus.
pub struct Generator {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<Box<dyn CanInterface>>>,
}

impl Generator {
    /// Starts transmitting `rate_hz` frames per second on `interface`, which must
    /// already be open. A `rate_hz` of 0 disables pacing: frames are sent as fast as
    /// the interface accepts them.
    ///
    /// A full transmit queue (`TxFull`) is retried with the same frame; any other
    /// send error ends the thread and is reported by [`Generator::failure`].
    ///
    /// # Errors
    ///
    /// Returns an error if the operating system cannot create the thread.
    pub fn spawn(interface: Box<dyn CanInterface>, rate_hz: u32) -> io::Result<Self> {
        let shared = Arc::new(Shared::default());
        let thread_shared = Arc::clone(&shared);
        let period = (rate_hz > 0).then(|| Duration::from_secs(1) / rate_hz);
        let thread = thread::Builder::new()
            .name("generator".into())
            .spawn(move || run(interface, period, &thread_shared))?;
        Ok(Self {
            shared,
            thread: Some(thread),
        })
    }

    /// Frames transmitted so far.
    #[must_use]
    pub fn sent(&self) -> u64 {
        self.shared.sent.load(Ordering::Relaxed)
    }

    /// The send error that ended the generator, if any.
    #[must_use]
    pub fn failure(&self) -> Option<DriverError> {
        self.shared
            .failure
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Stops sending and returns the summary with the interface, still open.
    ///
    /// Closing a PCAN channel may discard its transmit queue: close the interface only
    /// once the frames counted in `sent` had time to leave.
    ///
    /// # Panics
    ///
    /// Resumes the panic of the generator thread, if it panicked.
    pub fn halt(mut self) -> (GeneratorSummary, Box<dyn CanInterface>) {
        let interface = match self.join() {
            Some(Ok(interface)) => interface,
            Some(Err(panic)) => std::panic::resume_unwind(panic),
            None => unreachable!("the thread is only joined by halt or drop"),
        };
        let summary = GeneratorSummary {
            sent: self.sent(),
            failure: self.failure(),
        };
        (summary, interface)
    }

    /// Stops the thread, closes the interface and returns the number of frames
    /// transmitted and the failure, if any.
    pub fn stop(self) -> GeneratorSummary {
        let (summary, mut interface) = self.halt();
        let _ = interface.close();
        summary
    }

    fn join(&mut self) -> Option<thread::Result<Box<dyn CanInterface>>> {
        self.shared.stop.store(true, Ordering::Relaxed);
        let thread = self.thread.take()?;
        thread.thread().unpark();
        Some(thread.join())
    }
}

impl Drop for Generator {
    fn drop(&mut self) {
        if let Some(Ok(mut interface)) = self.join() {
            let _ = interface.close();
        }
    }
}

fn demo_frame(counter: u64) -> CanFrame {
    let raw = u16::try_from(counter % 0x800).expect("value below 0x800 fits in u16");
    let id = CanId::standard(raw).expect("value below 0x800 is a valid standard id");
    CanFrame::classic(id, &counter.to_le_bytes()).expect("8 bytes fit in a classic frame")
}

/// Sends until stopped or failed, then hands the interface back, still open.
fn run(
    mut interface: Box<dyn CanInterface>,
    period: Option<Duration>,
    shared: &Shared,
) -> Box<dyn CanInterface> {
    let mut counter: u64 = 0;
    let mut next = Instant::now();

    while !shared.stop.load(Ordering::Relaxed) {
        match interface.send(&demo_frame(counter)) {
            Ok(()) => {
                shared.sent.fetch_add(1, Ordering::Relaxed);
                counter = counter.wrapping_add(1);
            }
            Err(DriverError::TxFull) => {
                // Same frame again once the queue has drained; the schedule does not move.
                thread::park_timeout(TX_FULL_BACKOFF);
                continue;
            }
            Err(error) => {
                *shared
                    .failure
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner) = Some(error);
                break;
            }
        }

        if let Some(period) = period {
            next += period;
            let now = Instant::now();
            if next > now {
                thread::park_timeout(next - now);
            } else if now - next > MAX_LAG {
                next = now;
            }
        }
    }

    interface
}
