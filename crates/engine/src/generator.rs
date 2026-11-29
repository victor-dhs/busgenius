//! Demo frame generator: transmits classic frames at a fixed rate.
//!
//! Frame `n` has identifier `n % 0x800` and the 8 little-endian bytes of `n` as payload.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use busgenius_core::{CanFrame, CanId};
use busgenius_drivers::CanInterface;

/// When the generator lags further than this behind schedule, it skips ahead
/// instead of bursting to catch up.
const MAX_LAG: Duration = Duration::from_millis(100);

#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    sent: AtomicU64,
}

/// Transmits frames on an open [`CanInterface`] from a dedicated thread.
///
/// The thread stops, and closes the interface, on [`Generator::stop`] or on drop.
pub struct Generator {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Generator {
    /// Starts transmitting `rate_hz` frames per second (at least 1) on `interface`,
    /// which must already be open.
    ///
    /// # Errors
    ///
    /// Returns an error if the operating system cannot create the thread.
    pub fn spawn(interface: Box<dyn CanInterface>, rate_hz: u32) -> io::Result<Self> {
        let shared = Arc::new(Shared::default());
        let thread_shared = Arc::clone(&shared);
        let period = Duration::from_secs(1) / rate_hz.max(1);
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

    /// Stops the thread and returns the total number of frames transmitted.
    pub fn stop(mut self) -> u64 {
        self.shutdown();
        self.sent()
    }

    fn shutdown(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            let _ = thread.join();
        }
    }
}

impl Drop for Generator {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn demo_frame(counter: u64) -> CanFrame {
    let raw = u16::try_from(counter % 0x800).expect("value below 0x800 fits in u16");
    let id = CanId::standard(raw).expect("value below 0x800 is a valid standard id");
    CanFrame::classic(id, &counter.to_le_bytes()).expect("8 bytes fit in a classic frame")
}

fn run(mut interface: Box<dyn CanInterface>, period: Duration, shared: &Shared) {
    let mut counter: u64 = 0;
    let mut next = Instant::now();

    while !shared.stop.load(Ordering::Relaxed) {
        if interface.send(&demo_frame(counter)).is_ok() {
            shared.sent.fetch_add(1, Ordering::Relaxed);
        }
        counter = counter.wrapping_add(1);

        next += period;
        let now = Instant::now();
        if next > now {
            thread::park_timeout(next - now);
        } else if now - next > MAX_LAG {
            next = now;
        }
    }

    let _ = interface.close();
}
