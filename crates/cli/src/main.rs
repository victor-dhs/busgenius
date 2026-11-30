//! Busgenius command line tool.

mod check_sequence;
mod dump;
mod info;
mod list;
mod record;

use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

use anyhow::Context;
use busgenius_drivers::{CanInterface, ChannelConfig, VirtualBus};
use busgenius_engine::{Acquisition, Generator};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "busgenius", version, about = "Busgenius CAN tool")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run a generator and an acquisition on a virtual bus and print the throughput.
    Demo {
        /// Duration of the demo, in seconds.
        #[arg(long, default_value_t = 5, value_parser = clap::value_parser!(u64).range(1..))]
        seconds: u64,
        /// Generated frames per second.
        #[arg(long, default_value_t = 1_000, value_parser = clap::value_parser!(u32).range(1..=1_000_000))]
        rate: u32,
    },
    /// Record frames to a `.bglog` file from virtual buses or PCAN channels (`--interface`).
    Record(record::RecordArgs),
    /// Summarize a `.bglog` file.
    Info(info::InfoArgs),
    /// List the virtual bus and the attached PCAN channels.
    List,
    /// Verify that the counter payloads of a `.bglog` file are strictly consecutive.
    CheckSequence(check_sequence::CheckSequenceArgs),
    /// Print the frames of a `.bglog` file in candump log format (relative timestamps).
    ///
    /// Frames appear in file order; channels may interleave slightly out of time order.
    Dump(dump::DumpArgs),
}

fn main() -> anyhow::Result<ExitCode> {
    match Cli::parse().command {
        Command::Demo { seconds, rate } => demo(seconds, rate).map(|()| ExitCode::SUCCESS),
        Command::Record(args) => record::run(args),
        Command::Info(args) => info::run(args),
        Command::List => list::run(),
        Command::CheckSequence(args) => check_sequence::run(args),
        Command::Dump(args) => dump::run(args),
    }
}

fn demo(seconds: u64, rate: u32) -> anyhow::Result<()> {
    let bus = VirtualBus::new();

    let mut receiver = bus.connect();
    receiver
        .open(&ChannelConfig::default())
        .context("opening the receiving node")?;
    let acquisition =
        Acquisition::spawn(Box::new(receiver)).context("starting the acquisition thread")?;

    let mut transmitter = bus.connect();
    transmitter
        .open(&ChannelConfig::default())
        .context("opening the transmitting node")?;
    let generator =
        Generator::spawn(Box::new(transmitter), rate).context("starting the generator thread")?;

    for second in 1..=seconds {
        thread::sleep(Duration::from_secs(1));
        let stats = acquisition.stats();
        println!(
            "[{second:>3}s] received {:>9} frames | {:>8.0} frames/s",
            stats.frames_rx, stats.frames_per_sec
        );
    }

    let sent = generator.stop().sent;
    let deadline = Instant::now() + Duration::from_secs(1);
    while acquisition.stats().frames_rx < sent && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }
    let stats = acquisition.stats();
    acquisition.stop();

    println!(
        "Summary: {sent} sent, {} received, {} errors",
        stats.frames_rx, stats.errors
    );
    Ok(())
}
