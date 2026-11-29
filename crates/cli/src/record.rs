//! `busgenius record`: acquire frames and write them to a `.bglog` file.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::Context;
use busgenius_core::TimestampSource;
use busgenius_drivers::{CanInterface, ChannelConfig, VirtualBus};
use busgenius_engine::{Acquisition, AcquisitionConfig, Generator, Recorder, Tap};
use busgenius_logio::{ChannelInfo, LogHeader, LogWriter};
use clap::Args;

/// Batches the shared queue holds per channel: at least one second of traffic at 9 000
/// frames per second per channel (batches of 256 frames or 10 ms, about 100 per second).
const TAP_CAPACITY_BATCHES_PER_CHANNEL: usize = 200;
/// Longest wait for the acquisitions to receive everything the generators sent.
const DRAIN_TIMEOUT: Duration = Duration::from_secs(5);

/// Options of `busgenius record`.
#[derive(Args)]
pub struct RecordArgs {
    /// Log file to create; an existing file is never overwritten.
    #[arg(short, long, value_name = "PATH")]
    output: PathBuf,
    /// Number of virtual channels to record.
    #[arg(long, default_value_t = 2, value_parser = clap::value_parser!(u8).range(1..=8))]
    channels: u8,
    /// Generated frames per second, per channel.
    #[arg(long, default_value_t = 9_000, value_parser = clap::value_parser!(u32).range(1..=1_000_000))]
    rate: u32,
    /// Recording duration, in seconds.
    #[arg(long, default_value_t = 60, value_parser = clap::value_parser!(u64).range(1..))]
    duration: u64,
    /// Nominal bit rate of each channel, in bit/s.
    #[arg(long, default_value_t = 1_000_000)]
    bitrate: u32,
}

/// One channel of a recording session: where its frames come from.
///
/// Step 2 adds hardware sources next to [`open_virtual_sources`].
struct Source {
    channel: u8,
    name: String,
    timestamp_source: TimestampSource,
    receiver: Box<dyn CanInterface>,
    /// Traffic generator feeding a virtual bus; `None` for real adapters.
    transmitter: Option<Box<dyn CanInterface>>,
}

/// Opens `channels` virtual buses sharing one time origin, each with a receiving and
/// a transmitting node.
fn open_virtual_sources(channels: u8, bitrate: u32, epoch: Instant) -> anyhow::Result<Vec<Source>> {
    let config = ChannelConfig {
        bitrate,
        ..ChannelConfig::default()
    };
    (0..channels)
        .map(|channel| {
            let bus = VirtualBus::with_epoch(epoch);
            let open = || -> anyhow::Result<Box<dyn CanInterface>> {
                let mut node = bus.connect();
                node.open(&config)
                    .with_context(|| format!("opening virtual channel {channel}"))?;
                Ok(Box::new(node))
            };
            Ok(Source {
                channel,
                name: format!("virtual:{channel}"),
                timestamp_source: TimestampSource::Hardware,
                receiver: open()?,
                transmitter: Some(open()?),
            })
        })
        .collect()
}

fn wait_for(timeout: Duration, mut condition: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if condition() {
            return true;
        }
        thread::sleep(Duration::from_millis(10));
    }
    condition()
}

/// Sleeps one second, waking early when Ctrl+C was pressed. Returns `true` if interrupted.
fn sleep_one_second(interrupted: &AtomicBool) -> bool {
    for _ in 0..10 {
        if interrupted.load(Ordering::Relaxed) {
            return true;
        }
        thread::sleep(Duration::from_millis(100));
    }
    interrupted.load(Ordering::Relaxed)
}

/// Runs the recording. Exit code 0 means no frame was lost, 2 means at least one was.
pub fn run(args: RecordArgs) -> anyhow::Result<ExitCode> {
    let interrupted = Arc::new(AtomicBool::new(false));
    {
        let interrupted = Arc::clone(&interrupted);
        ctrlc::set_handler(move || interrupted.store(true, Ordering::Relaxed))
            .context("installing the Ctrl+C handler")?;
    }

    let epoch = Instant::now();
    let start_unix_us = i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .context("reading the system clock")?
            .as_micros(),
    )
    .context("system clock out of range")?;
    let sources = open_virtual_sources(args.channels, args.bitrate, epoch)?;

    let header = LogHeader {
        start_unix_us,
        channels: sources
            .iter()
            .map(|source| ChannelInfo {
                channel: source.channel,
                bitrate: args.bitrate,
                data_bitrate: 0,
                timestamp_source: source.timestamp_source,
                name: source.name.clone(),
            })
            .collect(),
    };
    let writer = LogWriter::create(&args.output, &header)
        .with_context(|| format!("creating {}", args.output.display()))?;

    let (tap, batches) =
        Tap::bounded(TAP_CAPACITY_BATCHES_PER_CHANNEL * usize::from(args.channels));
    let mut acquisitions = Vec::new();
    let mut transmitters = Vec::new();
    for source in sources {
        let config = AcquisitionConfig {
            channel: source.channel,
            timestamp_source: source.timestamp_source,
            ..AcquisitionConfig::default()
        };
        let acquisition = Acquisition::spawn_with(source.receiver, config)
            .with_context(|| format!("starting the acquisition of channel {}", source.channel))?;
        acquisition.subscribe(&tap);
        acquisitions.push(acquisition);
        transmitters.push(source.transmitter);
    }
    let losses = tap.losses();
    drop(tap);
    let recorder = Recorder::spawn(writer, batches).context("starting the recorder thread")?;

    let mut generators = Vec::new();
    for (channel, transmitter) in (0u8..).zip(transmitters) {
        generators.push(match transmitter {
            Some(node) => Some(
                Generator::spawn(node, args.rate)
                    .with_context(|| format!("starting the generator of channel {channel}"))?,
            ),
            None => None,
        });
    }

    for second in 1..=args.duration {
        if sleep_one_second(&interrupted) {
            break;
        }
        // The recorder only ends by itself on a write error: stop through the normal
        // sequence, whose `recorder.stop()` below reports the error (exit code 1).
        if recorder.is_finished() {
            eprintln!("error: the recorder stopped before the end of the recording");
            break;
        }
        for (channel, acquisition) in (0u8..).zip(&acquisitions) {
            let stats = acquisition.stats();
            println!(
                "[{second:>3}s] ch{channel} rx {} | {:.0} fps | lost {}",
                stats.frames_rx,
                stats.frames_per_sec,
                losses.lost(channel)
            );
        }
    }

    // Stop sequence: generators, then let the acquisitions catch up, then the rest.
    let sent: Vec<Option<u64>> = generators
        .into_iter()
        .map(|generator| generator.map(Generator::stop))
        .collect();
    wait_for(DRAIN_TIMEOUT, || {
        acquisitions
            .iter()
            .zip(&sent)
            .all(|(acquisition, sent)| sent.is_none_or(|n| acquisition.stats().frames_rx >= n))
    });
    let received: Vec<u64> = acquisitions
        .iter()
        .map(|acquisition| acquisition.stats().frames_rx)
        .collect();
    for acquisition in acquisitions {
        acquisition.stop();
    }
    let summary = recorder.stop().context("finishing the log file")?;

    let mut lossless = true;
    let mut total_written = 0;
    for (channel, (&received, sent)) in (0u8..).zip(received.iter().zip(&sent)) {
        let written = summary.channels.get(&channel);
        let frames_written = written.map_or(0, |c| c.frames_written);
        let recorder_lost = written.map_or(0, |c| c.frames_lost);
        let tap_lost = losses.lost(channel);
        total_written += frames_written;
        let sent_text = sent.map_or_else(|| "-".to_owned(), |n| n.to_string());
        println!(
            "ch{channel}: sent {sent_text}, received {received}, written {frames_written}, lost {tap_lost}"
        );
        if recorder_lost != tap_lost {
            println!(
                "ch{channel}: loss mismatch: tap counted {tap_lost}, recorder counted {recorder_lost}"
            );
            lossless = false;
        }
        if tap_lost > 0 || sent.is_some_and(|n| received < n) {
            lossless = false;
        }
    }
    println!(
        "Summary: {total_written} frames written to {}",
        args.output.display()
    );
    Ok(if lossless {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(2)
    })
}
