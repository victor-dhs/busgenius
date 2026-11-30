//! Demo wiring: a virtual bus fed by a generator and read by an acquisition thread.

use std::error::Error;
use std::sync::Mutex;

use busgenius_drivers::{CanInterface, ChannelConfig, VirtualBus};
use busgenius_engine::{Acquisition, Generator};
use serde::Serialize;
use tauri::State;

/// Rate of the generator started with the application.
const DEFAULT_RATE_HZ: u32 = 1_000;

/// Highest generator rate accepted from the UI (same bound as the CLI).
const MAX_RATE_HZ: u32 = 1_000_000;

/// Snapshot sent to the UI by `get_stats`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsDto {
    frames_rx: u64,
    frames_per_sec: f64,
    errors: u64,
    generator_running: bool,
}

/// Virtual bus, acquisition and optional generator owned by the application.
pub struct DemoState {
    bus: VirtualBus,
    /// `None` once [`DemoState::shutdown`] has run.
    acquisition: Option<Acquisition>,
    generator: Option<Generator>,
}

impl DemoState {
    /// Creates the bus, starts the acquisition and a generator at the default rate.
    pub fn start() -> Result<Self, Box<dyn Error>> {
        let bus = VirtualBus::new();
        let mut receiver = bus.connect();
        receiver.open(&ChannelConfig::default())?;
        let acquisition = Acquisition::spawn(Box::new(receiver))?;
        let mut state = Self {
            bus,
            acquisition: Some(acquisition),
            generator: None,
        };
        state.start_generator(DEFAULT_RATE_HZ)?;
        Ok(state)
    }

    fn start_generator(&mut self, rate_hz: u32) -> Result<(), Box<dyn Error>> {
        if !(1..=MAX_RATE_HZ).contains(&rate_hz) {
            return Err(format!("rate must be between 1 and {MAX_RATE_HZ} Hz").into());
        }
        self.stop_generator();
        let mut transmitter = self.bus.connect();
        transmitter.open(&ChannelConfig::default())?;
        self.generator = Some(Generator::spawn(Box::new(transmitter), rate_hz)?);
        Ok(())
    }

    fn stop_generator(&mut self) {
        if let Some(generator) = self.generator.take() {
            let _ = generator.stop();
        }
    }

    /// Stops the generator, then the acquisition, joining both threads.
    ///
    /// Tauri exits the process without dropping managed state, so this is called
    /// explicitly on `RunEvent::Exit`.
    pub fn shutdown(&mut self) {
        self.stop_generator();
        if let Some(acquisition) = self.acquisition.take() {
            acquisition.stop();
        }
    }

    fn stats(&self) -> StatsDto {
        let (frames_rx, frames_per_sec, errors) =
            self.acquisition
                .as_ref()
                .map_or((0, 0.0, 0), |acquisition| {
                    let stats = acquisition.stats();
                    (stats.frames_rx, stats.frames_per_sec, stats.errors)
                });
        StatsDto {
            frames_rx,
            frames_per_sec,
            errors,
            generator_running: self.generator.is_some(),
        }
    }
}

type SharedState<'a> = State<'a, Mutex<DemoState>>;

fn lock<'a>(state: &'a SharedState<'_>) -> Result<std::sync::MutexGuard<'a, DemoState>, String> {
    state
        .lock()
        .map_err(|_| "demo state is poisoned".to_owned())
}

/// Returns the acquisition counters.
#[tauri::command]
pub fn get_stats(state: SharedState<'_>) -> Result<StatsDto, String> {
    Ok(lock(&state)?.stats())
}

/// (Re)starts the generator at `rate_hz` frames per second.
#[tauri::command]
pub fn start_generator(state: SharedState<'_>, rate_hz: u32) -> Result<(), String> {
    lock(&state)?
        .start_generator(rate_hz)
        .map_err(|e| e.to_string())
}

/// Stops the generator.
#[tauri::command]
pub fn stop_generator(state: SharedState<'_>) -> Result<(), String> {
    lock(&state)?.stop_generator();
    Ok(())
}
