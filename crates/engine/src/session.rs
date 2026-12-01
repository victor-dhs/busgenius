//! Live session: one or more sources acquired into a shared [`TraceStore`] (spec §5.3).

use std::io;
use std::ops::RangeInclusive;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use busgenius_core::TimestampSource;
use busgenius_drivers::{CanInterface, ChannelConfig, DriverError, VirtualBus};

use crate::acquisition::{Acquisition, AcquisitionConfig, AcquisitionStats, TimeOffset};
use crate::batch::Batch;
use crate::generator::Generator;
use crate::tap::{Losses, Tap};
use crate::trace::TraceStore;

/// Interface name of the local virtual bus with its built-in generator.
pub const VIRTUAL_INTERFACE: &str = "virtual";
/// Accepted generator rates of a virtual source, in frames per second.
const VIRTUAL_RATES: RangeInclusive<u32> = 1..=1_000_000;
/// Batches the shared queue holds per source (same sizing as `busgenius record`).
const TAP_CAPACITY_BATCHES_PER_SOURCE: usize = 200;

/// What to open for one source of a [`LiveSession`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceConfig {
    /// `"virtual"` for a local virtual bus with a generator, or a hardware name such as
    /// `pcan:usb1`.
    pub interface: String,
    /// Nominal bit rate, in bit/s.
    pub bitrate: u32,
    /// Do not acknowledge frames (hardware). On `virtual`, only the receiving node is
    /// listen-only; the generator still transmits.
    pub listen_only: bool,
    /// Generated frames per second on `virtual` (1 to 1 000 000); ignored otherwise.
    pub virtual_rate_hz: u32,
}

/// Error returned when a [`LiveSession`] cannot be opened.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    /// An interface could not be opened.
    #[error("{interface}: {source}")]
    Driver {
        /// Name of the interface that failed.
        interface: String,
        /// Error returned by the driver.
        source: DriverError,
    },
    /// The generator rate of a virtual source is outside 1..=1 000 000 frames/s.
    #[error("invalid virtual generator rate {0} (expected 1 to 1000000 frames/s)")]
    InvalidRate(u32),
    /// A session thread could not be started.
    #[error("cannot start a session thread: {0}")]
    Thread(#[from] io::Error),
}

/// State of one source of a [`LiveSession`].
#[derive(Debug, Clone, PartialEq)]
pub struct SourceStatus {
    /// Interface name.
    pub name: String,
    /// Acquisition counters, including the last bus state.
    pub stats: AcquisitionStats,
    /// Frames of this source dropped because the trace feeder lagged behind.
    pub tap_lost: u64,
    /// `true` once the acquisition ended on its own (adapter disconnected).
    pub ended: bool,
}

/// An opened interface waiting for its acquisition.
struct OpenedSource {
    name: String,
    interface: Box<dyn CanInterface>,
    timestamp_source: TimestampSource,
    time_offset: TimeOffset,
    /// Open transmitting node of a virtual bus, with its rate.
    generator: Option<(Box<dyn CanInterface>, u32)>,
}

impl OpenedSource {
    fn close(mut self) {
        let _ = self.interface.close();
        if let Some((mut node, _)) = self.generator {
            let _ = node.close();
        }
    }
}

/// Acquisition of one or more sources into a shared [`TraceStore`].
///
/// Every source has its own [`Acquisition`] (channel = index of the source); all of them
/// feed one [`Tap`], drained by a feeder thread that pushes each batch into the store.
/// Closing (or dropping) the session stops every thread and closes the interfaces; the
/// store keeps its trace.
///
/// The caller must not hold the [`TraceStore`] lock while closing or dropping the
/// session: the feeder may need it to push its last batches before it can finish, so
/// closing would deadlock.
pub struct LiveSession {
    names: Vec<String>,
    acquisitions: Vec<Acquisition>,
    generators: Vec<Generator>,
    losses: Losses,
    feeder: Option<JoinHandle<()>>,
}

impl LiveSession {
    /// Opens every source, then clears `store` and starts feeding it.
    ///
    /// All interfaces are opened before anything else: if one fails, those already
    /// opened are closed and `store` is left untouched. Hardware sources share one
    /// epoch ([`TimeOffset::FromFirstFrame`]); each `virtual` source is a local bus
    /// stamped against that epoch, with a [`Generator`] at `virtual_rate_hz`. No
    /// generator is ever started on a hardware interface.
    ///
    /// # Errors
    ///
    /// [`SessionError::InvalidRate`] for a virtual rate outside 1..=1 000 000 (checked
    /// before opening anything), [`SessionError::Driver`] if an interface cannot be
    /// opened, [`SessionError::Thread`] if a thread cannot be started.
    pub fn open(
        sources: &[SourceConfig],
        store: Arc<Mutex<TraceStore>>,
    ) -> Result<Self, SessionError> {
        check_source_count(sources.iter().map(|s| s.interface.as_str()))?;
        for source in sources {
            if source.interface == VIRTUAL_INTERFACE
                && !VIRTUAL_RATES.contains(&source.virtual_rate_hz)
            {
                return Err(SessionError::InvalidRate(source.virtual_rate_hz));
            }
        }

        let epoch = Instant::now();
        let mut opened: Vec<OpenedSource> = Vec::with_capacity(sources.len());
        for source in sources {
            match open_source(source, epoch) {
                Ok(source) => opened.push(source),
                Err(error) => {
                    opened.into_iter().for_each(OpenedSource::close);
                    return Err(error);
                }
            }
        }
        Self::start(opened, &store)
    }

    /// Same as [`LiveSession::open`] from interfaces that are already open.
    ///
    /// Each entry is `(name, interface, timestamp source)`; timestamps are mapped to a
    /// common epoch with [`TimeOffset::FromFirstFrame`]. No generator is started.
    ///
    /// # Errors
    ///
    /// [`SessionError::Thread`] if a thread cannot be started, or
    /// [`SessionError::Driver`] for more than 256 interfaces (the given interfaces are
    /// then closed and `store` is left untouched).
    pub fn open_interfaces(
        interfaces: Vec<(String, Box<dyn CanInterface>, TimestampSource)>,
        store: Arc<Mutex<TraceStore>>,
    ) -> Result<Self, SessionError> {
        let epoch = Instant::now();
        let opened: Vec<OpenedSource> = interfaces
            .into_iter()
            .map(|(name, interface, timestamp_source)| OpenedSource {
                name,
                interface,
                timestamp_source,
                time_offset: TimeOffset::FromFirstFrame { epoch },
                generator: None,
            })
            .collect();
        if let Err(error) = check_source_count(opened.iter().map(|s| s.name.as_str())) {
            opened.into_iter().for_each(OpenedSource::close);
            return Err(error);
        }
        Self::start(opened, &store)
    }

    /// Clears the store, then starts the feeder, the acquisitions and the generators.
    fn start(
        sources: Vec<OpenedSource>,
        store: &Arc<Mutex<TraceStore>>,
    ) -> Result<Self, SessionError> {
        let capacity = TAP_CAPACITY_BATCHES_PER_SOURCE * sources.len().max(1);
        let (tap, batches) = Tap::bounded(capacity);
        let feeder_store = Arc::clone(store);
        let feeder = thread::Builder::new()
            .name("trace-feeder".into())
            .spawn(move || {
                // Ends once every sender (the acquisitions' taps) is gone.
                for batch in batches {
                    push_batch(&feeder_store, &batch);
                }
            });
        let feeder = match feeder {
            Ok(feeder) => feeder,
            Err(error) => {
                sources.into_iter().for_each(OpenedSource::close);
                return Err(error.into());
            }
        };

        // Nothing has been sent to the tap yet: the feeder cannot push before this.
        store.lock().unwrap_or_else(PoisonError::into_inner).clear();

        // From here on, an early return drops `session`, which stops what was started.
        let mut session = Self {
            names: sources.iter().map(|s| s.name.clone()).collect(),
            acquisitions: Vec::with_capacity(sources.len()),
            generators: Vec::new(),
            losses: tap.losses(),
            feeder: Some(feeder),
        };
        let mut generator_nodes = Vec::new();
        for (channel, source) in (0u8..).zip(sources) {
            let config = AcquisitionConfig {
                channel,
                timestamp_source: source.timestamp_source,
                time_offset: source.time_offset,
                ..AcquisitionConfig::default()
            };
            generator_nodes.extend(source.generator);
            // Subscribed before the first read: a source that ends at once still
            // delivers its frames.
            let acquisition = Acquisition::spawn_subscribed(source.interface, config, &tap)?;
            session.acquisitions.push(acquisition);
        }
        // Only the acquisitions hold senders now.
        drop(tap);
        for (node, rate_hz) in generator_nodes {
            session.generators.push(Generator::spawn(node, rate_hz)?);
        }
        Ok(session)
    }

    /// State of every source, in channel order.
    #[must_use]
    pub fn status(&self) -> Vec<SourceStatus> {
        (0u8..)
            .zip(self.names.iter().zip(&self.acquisitions))
            .map(|(channel, (name, acquisition))| SourceStatus {
                name: name.clone(),
                stats: acquisition.stats(),
                tap_lost: self.losses.lost(channel),
                ended: acquisition.is_finished(),
            })
            .collect()
    }

    /// Interface names, in channel order.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.names.clone()
    }

    /// Stops the generators, the acquisitions (closing their interfaces) and the
    /// feeder. The store keeps its trace.
    ///
    /// Do not hold the store lock while calling this (or while dropping the session):
    /// the feeder needs it to finish, so `close` would deadlock.
    pub fn close(mut self) {
        self.shutdown();
    }

    /// Never panics: thread panics are swallowed.
    fn shutdown(&mut self) {
        // Dropping stops each thread and closes its interface.
        self.generators.clear();
        // The acquisitions drop their taps when their threads end.
        self.acquisitions.clear();
        if let Some(feeder) = self.feeder.take() {
            let _ = feeder.join();
        }
    }
}

impl Drop for LiveSession {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Pushes one batch, holding the store lock only for that push.
fn push_batch(store: &Mutex<TraceStore>, batch: &Batch) {
    store
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(&batch.frames);
}

/// Refuses more sources than there are channel numbers.
fn check_source_count<'a>(
    mut names: impl ExactSizeIterator<Item = &'a str>,
) -> Result<(), SessionError> {
    let max = usize::from(u8::MAX) + 1;
    if names.len() > max {
        let interface = names.nth(max).unwrap_or_default().to_owned();
        return Err(SessionError::Driver {
            interface,
            source: DriverError::Unsupported("more than 256 sources"),
        });
    }
    Ok(())
}

/// Opens the interface(s) of one source.
fn open_source(source: &SourceConfig, epoch: Instant) -> Result<OpenedSource, SessionError> {
    let config = ChannelConfig {
        bitrate: source.bitrate,
        listen_only: source.listen_only,
        ..ChannelConfig::default()
    };
    let driver_error = |error| SessionError::Driver {
        interface: source.interface.clone(),
        source: error,
    };
    if source.interface == VIRTUAL_INTERFACE {
        let bus = VirtualBus::with_epoch(epoch);
        let mut receiver = bus.connect();
        receiver.open(&config).map_err(driver_error)?;
        let mut transmitter = bus.connect();
        let transmit = ChannelConfig {
            listen_only: false,
            ..config
        };
        transmitter.open(&transmit).map_err(driver_error)?;
        Ok(OpenedSource {
            name: source.interface.clone(),
            interface: Box::new(receiver),
            timestamp_source: TimestampSource::Hardware,
            time_offset: TimeOffset::Fixed(0),
            generator: Some((Box::new(transmitter), source.virtual_rate_hz)),
        })
    } else {
        let interface =
            busgenius_drivers::open_by_name(&source.interface, &config).map_err(driver_error)?;
        Ok(OpenedSource {
            name: source.interface.clone(),
            interface,
            timestamp_source: TimestampSource::Hardware,
            time_offset: TimeOffset::FromFirstFrame { epoch },
            generator: None,
        })
    }
}
