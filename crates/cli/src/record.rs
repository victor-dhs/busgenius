//! `busgenius record`: acquire frames and write them to a `.bglog` file.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::Context;
use busgenius_core::TimestampSource;
use busgenius_drivers::{CanInterface, ChannelConfig, PcanInterface, VirtualBus};
use busgenius_engine::{Acquisition, AcquisitionConfig, Generator, Recorder, Tap, TimeOffset};
use busgenius_logio::{ChannelInfo, LogHeader, LogWriter};
use clap::Args;

/// Batches the shared queue holds per channel: at least one second of traffic at 9 000
/// frames per second per channel (batches of 256 frames or 10 ms, about 100 per second).
const TAP_CAPACITY_BATCHES_PER_CHANNEL: usize = 200;
/// Longest wait for the acquisitions to receive everything the generators sent.
const DRAIN_TIMEOUT: Duration = Duration::from_secs(5);
/// Default number of virtual channels.
const DEFAULT_VIRTUAL_CHANNELS: u8 = 2;
/// Default generated frames per second on virtual channels.
const DEFAULT_VIRTUAL_RATE: u32 = 9_000;
/// Most hardware channels recorded at once.
const MAX_INTERFACES: usize = 8;

/// Options of `busgenius record`.
#[derive(Args)]
pub struct RecordArgs {
    /// Log file to create; an existing file is never overwritten.
    #[arg(short, long, value_name = "PATH")]
    output: PathBuf,
    /// Number of virtual channels to record (default 2).
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=8), conflicts_with = "interface")]
    channels: Option<u8>,
    /// Hardware channel to record, e.g. `pcan:usb1`; repeat for several (1 to 8).
    #[arg(long = "interface", value_name = "NAME")]
    interface: Vec<String>,
    /// Hardware channel that only transmits generated traffic (not recorded).
    #[arg(long, value_name = "NAME", requires = "interface")]
    generate: Option<String>,
    /// Generated frames per second, per channel (0 = full load, hardware only).
    ///
    /// Virtual channels default to 9000. With `--interface`, required with
    /// `--generate` and refused without it.
    #[arg(long, value_parser = clap::value_parser!(u32).range(0..=1_000_000))]
    rate: Option<u32>,
    /// Recording duration, in seconds.
    #[arg(long, default_value_t = 60, value_parser = clap::value_parser!(u64).range(1..))]
    duration: u64,
    /// Nominal bit rate of each channel, in bit/s.
    #[arg(long, default_value_t = 1_000_000)]
    bitrate: u32,
    /// Do not acknowledge frames on the recorded hardware channels.
    #[arg(long)]
    listen_only: bool,
}

/// Validated shape of a recording session.
#[derive(Debug, PartialEq, Eq)]
enum Plan {
    Virtual {
        channels: u8,
        rate: u32,
    },
    Hardware {
        interfaces: Vec<String>,
        /// Transmit-only channel and its rate.
        generate: Option<(String, u32)>,
    },
}

/// Checks everything clap cannot, without opening an interface or creating a file.
fn validate(args: &RecordArgs) -> anyhow::Result<Plan> {
    if args.interface.is_empty() {
        if args.listen_only {
            anyhow::bail!("--listen-only only applies with --interface");
        }
        let rate = args.rate.unwrap_or(DEFAULT_VIRTUAL_RATE);
        if rate == 0 {
            anyhow::bail!("--rate 0 needs a hardware --generate channel");
        }
        return Ok(Plan::Virtual {
            channels: args.channels.unwrap_or(DEFAULT_VIRTUAL_CHANNELS),
            rate,
        });
    }

    if args.interface.len() > MAX_INTERFACES {
        anyhow::bail!("at most {MAX_INTERFACES} --interface channels are supported");
    }
    let mut seen: Vec<&String> = Vec::new();
    for name in args.interface.iter().chain(&args.generate) {
        if seen.contains(&name) {
            anyhow::bail!("interface \"{name}\" is given more than once");
        }
        seen.push(name);
        parse_interface(name)?;
    }
    let generate = match (&args.generate, args.rate) {
        (Some(name), Some(rate)) => Some((name.clone(), rate)),
        (Some(_), None) => anyhow::bail!("--generate needs an explicit --rate (0 = full load)"),
        (None, Some(_)) => anyhow::bail!("--rate only applies with --generate"),
        (None, None) => None,
    };
    Ok(Plan::Hardware {
        interfaces: args.interface.clone(),
        generate,
    })
}

/// Builds the interface called `name` without opening it.
fn parse_interface(name: &str) -> anyhow::Result<PcanInterface> {
    if name.starts_with("pcan:") {
        PcanInterface::new(name).with_context(|| format!("interface \"{name}\""))
    } else {
        anyhow::bail!("unknown interface \"{name}\" (expected pcan:usbN)")
    }
}

/// Opens the hardware interface called `name`.
///
/// `name` was already checked by [`validate`].
fn open_interface(name: &str, config: &ChannelConfig) -> anyhow::Result<Box<dyn CanInterface>> {
    busgenius_drivers::open_by_name(name, config).with_context(|| format!("opening {name}"))
}

/// One channel of a recording session: where its frames come from.
struct Source {
    channel: u8,
    name: String,
    timestamp_source: TimestampSource,
    time_offset: TimeOffset,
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
                time_offset: TimeOffset::Fixed(0),
                receiver: open()?,
                transmitter: Some(open()?),
            })
        })
        .collect()
}

/// Opens the recorded hardware channels, numbered in order, sharing one session epoch.
fn open_hardware_sources(
    interfaces: &[String],
    config: &ChannelConfig,
    epoch: Instant,
) -> anyhow::Result<Vec<Source>> {
    (0u8..)
        .zip(interfaces)
        .map(|(channel, name)| {
            Ok(Source {
                channel,
                name: name.clone(),
                timestamp_source: TimestampSource::Hardware,
                time_offset: TimeOffset::FromFirstFrame { epoch },
                receiver: open_interface(name, config)?,
                transmitter: None,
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

/// Longest single sleep, so Ctrl+C is noticed quickly.
const SLEEP_STEP: Duration = Duration::from_millis(100);

/// Sleeps until `deadline`, waking early when Ctrl+C was pressed. Returns `true` if
/// interrupted.
///
/// Sleeping towards an absolute deadline keeps a long recording on time: relative
/// sleeps overshoot slightly on Windows (about 1 ms each) and the overshoot adds up.
fn sleep_until(deadline: Instant, interrupted: &AtomicBool) -> bool {
    loop {
        if interrupted.load(Ordering::Relaxed) {
            return true;
        }
        let now = Instant::now();
        if now >= deadline {
            return false;
        }
        thread::sleep((deadline - now).min(SLEEP_STEP));
    }
}

/// Reports, once, each acquisition whose thread ended on its own. Returns `true` if any
/// acquisition has ended.
fn report_ended(acquisitions: &[Acquisition], ended: &mut [bool]) -> bool {
    for ((channel, acquisition), ended) in (0u8..).zip(acquisitions).zip(ended.iter_mut()) {
        if !*ended && acquisition.is_finished() {
            eprintln!("ch{channel}: interface disconnected");
            *ended = true;
        }
    }
    ended.iter().any(|&ended| ended)
}

/// Runs the recording. Exit code 0 means nothing was lost, 2 means a loss, an overrun, a
/// receive error, a frame count mismatch, a channel that ended early (disconnected) or a
/// generator failure.
pub fn run(args: RecordArgs) -> anyhow::Result<ExitCode> {
    // Everything that can be refused is refused before any interface or file is touched.
    let plan = validate(&args)?;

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

    let (sources, mut hardware_generator, generator_rate) = match &plan {
        Plan::Virtual { channels, rate } => (
            open_virtual_sources(*channels, args.bitrate, epoch)?,
            None,
            *rate,
        ),
        Plan::Hardware {
            interfaces,
            generate,
        } => {
            let recorded = ChannelConfig {
                bitrate: args.bitrate,
                listen_only: args.listen_only,
                ..ChannelConfig::default()
            };
            let sources = open_hardware_sources(interfaces, &recorded, epoch)?;
            let transmit = ChannelConfig {
                bitrate: args.bitrate,
                listen_only: false,
                ..ChannelConfig::default()
            };
            match generate {
                Some((name, rate)) => (sources, Some(open_interface(name, &transmit)?), *rate),
                None => (sources, None, 0),
            }
        }
    };
    let channel_count = sources.len();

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

    let (tap, batches) = Tap::bounded(TAP_CAPACITY_BATCHES_PER_CHANNEL * channel_count);
    let mut acquisitions = Vec::new();
    let mut transmitters = Vec::new();
    for source in sources {
        let config = AcquisitionConfig {
            channel: source.channel,
            timestamp_source: source.timestamp_source,
            time_offset: source.time_offset,
            ..AcquisitionConfig::default()
        };
        // Subscribed before the first read, so no early batch can miss the recorder.
        let acquisition = Acquisition::spawn_subscribed(source.receiver, config, &tap)
            .with_context(|| format!("starting the acquisition of channel {}", source.channel))?;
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
                Generator::spawn(node, generator_rate)
                    .with_context(|| format!("starting the generator of channel {channel}"))?,
            ),
            None => None,
        });
    }
    let hardware_generator = hardware_generator
        .take()
        .map(|node| {
            Generator::spawn(node, generator_rate).context("starting the hardware generator")
        })
        .transpose()?;

    let mut ended = vec![false; channel_count];
    let mut generator_reported = false;
    let start = Instant::now();
    for second in 1..=args.duration {
        if sleep_until(start + Duration::from_secs(second), &interrupted) {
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
                "[{second:>3}s] ch{channel} rx {} | {:.0} fps | lost {} | overruns {}",
                stats.frames_rx,
                stats.frames_per_sec,
                losses.lost(channel),
                stats.driver_overruns
            );
        }
        if report_ended(&acquisitions, &mut ended) {
            break;
        }
        if let Some(error) = hardware_generator.as_ref().and_then(Generator::failure) {
            eprintln!("generator: failed: {error}");
            generator_reported = true;
            break;
        }
    }

    // Stop sequence: halt the generators with their channels still open (closing a PCAN
    // channel may discard its transmit queue), let the acquisitions receive everything
    // that was sent, then close the generator channels and stop the rest.
    let mut generator_interfaces = Vec::new();
    let mut sent: Vec<Option<u64>> = Vec::with_capacity(channel_count);
    for generator in generators {
        sent.push(generator.map(|generator| {
            let (summary, interface) = generator.halt();
            generator_interfaces.push(interface);
            summary.sent
        }));
    }
    let mut generator_failure = None;
    if let Some(generator) = hardware_generator {
        // All recorded channels share the generator's bus.
        let (summary, interface) = generator.halt();
        generator_interfaces.push(interface);
        println!("generator: sent {}", summary.sent);
        generator_failure = summary.failure;
        sent = vec![Some(summary.sent); channel_count];
    }
    wait_for(DRAIN_TIMEOUT, || {
        acquisitions.iter().zip(&sent).all(|(acquisition, sent)| {
            // A disconnected channel will not receive anything more.
            acquisition.is_finished() || sent.is_none_or(|n| acquisition.stats().frames_rx >= n)
        })
    });
    for mut interface in generator_interfaces {
        let _ = interface.close();
    }
    report_ended(&acquisitions, &mut ended);
    // Counters read after each thread has ended, so they include its final batch.
    let final_stats: Vec<_> = acquisitions.into_iter().map(Acquisition::stop).collect();
    let summary = recorder.stop().context("finishing the log file")?;

    let mut lossless = true;
    if let Some(error) = &generator_failure {
        if !generator_reported {
            println!("generator: failed: {error}");
        }
        lossless = false;
    }
    let mut total_written = 0;
    for (channel, ((stats, sent), ended)) in (0u8..).zip(final_stats.iter().zip(&sent).zip(&ended))
    {
        let received = stats.frames_rx;
        let overruns = stats.driver_overruns;
        let errors = stats.errors;
        let written = summary.channels.get(&channel);
        let frames_written = written.map_or(0, |c| c.frames_written);
        let recorder_lost = written.map_or(0, |c| c.frames_lost);
        let tap_lost = losses.lost(channel);
        total_written += frames_written;
        let sent_text = sent.map_or_else(|| "-".to_owned(), |n| n.to_string());
        println!(
            "ch{channel}: sent {sent_text}, received {received}, written {frames_written}, lost {tap_lost}, overruns {overruns}, errors {errors}"
        );
        if recorder_lost != tap_lost {
            println!(
                "ch{channel}: loss mismatch: tap counted {tap_lost}, recorder counted {recorder_lost}"
            );
            lossless = false;
        }
        if received != frames_written.saturating_add(tap_lost) {
            println!(
                "ch{channel}: count mismatch: received {received}, written {frames_written}, lost {tap_lost}"
            );
            lossless = false;
        }
        if let Some(n) = *sent {
            if received < n {
                println!("ch{channel}: {} frames not received", n - received);
                lossless = false;
            } else if received > n {
                println!(
                    "ch{channel}: {} extra frames (error frames or foreign traffic)",
                    received - n
                );
                lossless = false;
            }
        }
        if tap_lost > 0 || overruns > 0 || errors > 0 || *ended {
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

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;
    use std::time::{Duration, Instant};

    use super::sleep_until;

    #[test]
    fn sleep_until_reaches_the_deadline_without_accumulating_overshoot() {
        let interrupted = AtomicBool::new(false);
        let start = Instant::now();
        for step in 1..=5 {
            assert!(!sleep_until(
                start + Duration::from_millis(60 * step),
                &interrupted
            ));
            assert!(start.elapsed() >= Duration::from_millis(60 * step));
        }
        // Each wait targets the absolute deadline, so the overshoot of earlier
        // sleeps is absorbed instead of adding up.
        assert!(
            start.elapsed() < Duration::from_millis(300 + 150),
            "{:?}",
            start.elapsed()
        );
    }

    #[test]
    fn sleep_until_returns_at_once_when_interrupted() {
        let interrupted = AtomicBool::new(true);
        let started = Instant::now();
        assert!(sleep_until(started + Duration::from_secs(10), &interrupted));
        assert!(started.elapsed() < Duration::from_millis(50));
    }
}
