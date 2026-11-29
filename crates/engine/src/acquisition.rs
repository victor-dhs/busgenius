//! Dedicated acquisition thread reading an interface and keeping counters.
//!
//! Minimal version for milestone M0: no ring buffer nor fan-out yet (milestone M1).

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use busgenius_drivers::{CanInterface, DriverError};

const RECV_TIMEOUT: Duration = Duration::from_millis(10);
const RATE_WINDOW: Duration = Duration::from_secs(1);

/// Snapshot of the acquisition counters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcquisitionStats {
    /// Frames received since the start.
    pub frames_rx: u64,
    /// Frames per second over the last complete one-second window.
    pub frames_per_sec: f64,
    /// Receive errors since the start.
    pub errors: u64,
}

#[derive(Default)]
struct Counters {
    stop: AtomicBool,
    frames_rx: AtomicU64,
    errors: AtomicU64,
    /// `f64` stored as its bit pattern.
    frames_per_sec_bits: AtomicU64,
}

/// Reads an open [`CanInterface`] on a dedicated thread.
///
/// The thread stops, and closes the interface, on [`Acquisition::stop`] or on drop.
pub struct Acquisition {
    counters: Arc<Counters>,
    thread: Option<JoinHandle<()>>,
}

impl Acquisition {
    /// Starts reading `interface`, which must already be open.
    ///
    /// # Errors
    ///
    /// Returns an error if the operating system cannot create the thread.
    pub fn spawn(interface: Box<dyn CanInterface>) -> io::Result<Self> {
        let counters = Arc::new(Counters::default());
        let thread_counters = Arc::clone(&counters);
        let thread = thread::Builder::new()
            .name("acq".into())
            .spawn(move || run(interface, &thread_counters))?;
        Ok(Self {
            counters,
            thread: Some(thread),
        })
    }

    /// Current counters.
    #[must_use]
    pub fn stats(&self) -> AcquisitionStats {
        AcquisitionStats {
            frames_rx: self.counters.frames_rx.load(Ordering::Relaxed),
            frames_per_sec: f64::from_bits(
                self.counters.frames_per_sec_bits.load(Ordering::Relaxed),
            ),
            errors: self.counters.errors.load(Ordering::Relaxed),
        }
    }

    /// Stops the thread and waits for it to finish.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        self.counters.stop.store(true, Ordering::Relaxed);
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

fn run(mut interface: Box<dyn CanInterface>, counters: &Counters) {
    let mut window_start = Instant::now();
    let mut window_frames: u32 = 0;

    while !counters.stop.load(Ordering::Relaxed) {
        match interface.recv(RECV_TIMEOUT) {
            Ok(Some(_frame)) => {
                counters.frames_rx.fetch_add(1, Ordering::Relaxed);
                window_frames = window_frames.saturating_add(1);
            }
            Ok(None) => {}
            Err(DriverError::Disconnected | DriverError::NotOpen) => break,
            Err(_) => {
                counters.errors.fetch_add(1, Ordering::Relaxed);
                // Avoid spinning at 100% CPU when the driver keeps failing immediately.
                thread::sleep(RECV_TIMEOUT);
            }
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
}
