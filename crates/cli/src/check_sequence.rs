//! `busgenius check-sequence`: verify the counter payloads of a `.bglog` recording.

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Context;
use busgenius_logio::LogReader;
use clap::Args;

/// Options of `busgenius check-sequence`.
#[derive(Args)]
pub struct CheckSequenceArgs {
    /// Log file to verify.
    #[arg(value_name = "PATH")]
    path: PathBuf,
}

/// Verdict of one channel: the counters must be strictly consecutive.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ChannelSequence {
    pub channel: u8,
    /// Counter frames seen.
    pub frames: u64,
    pub first: Option<u64>,
    pub last: Option<u64>,
    pub gaps: u64,
    pub missing: u64,
    pub duplicates: u64,
    pub out_of_order: u64,
    /// Frames that are not 8-byte data frames.
    pub ignored: u64,
}

impl ChannelSequence {
    fn is_ok(&self) -> bool {
        self.frames > 0 && self.gaps == 0 && self.duplicates == 0 && self.out_of_order == 0
    }

    fn push(&mut self, counter: u64) {
        self.frames += 1;
        match self.last {
            None => {
                self.first = Some(counter);
                self.last = Some(counter);
            }
            Some(previous) => {
                if counter == previous.wrapping_add(1) {
                    // consecutive
                } else if counter > previous {
                    self.gaps += 1;
                    self.missing += counter - previous - 1;
                } else if counter == previous {
                    self.duplicates += 1;
                } else {
                    self.out_of_order += 1;
                }
                self.last = Some(previous.max(counter));
            }
        }
    }
}

/// Checks every channel of the header. Frames on channels absent from the header are skipped.
pub fn check(reader: &LogReader) -> anyhow::Result<Vec<ChannelSequence>> {
    let mut sequences: Vec<ChannelSequence> = reader
        .header()
        .channels
        .iter()
        .map(|info| ChannelSequence {
            channel: info.channel,
            ..ChannelSequence::default()
        })
        .collect();
    for frame in reader.frames() {
        let frame = frame.context("reading frames")?;
        let Some(sequence) = sequences.iter_mut().find(|s| s.channel == frame.channel()) else {
            continue;
        };
        let counter = if frame.is_error() || frame.is_remote() {
            None
        } else {
            <[u8; 8]>::try_from(frame.data())
                .ok()
                .map(u64::from_le_bytes)
        };
        match counter {
            Some(counter) => sequence.push(counter),
            None => sequence.ignored += 1,
        }
    }
    Ok(sequences)
}

/// Prints the verdict. Exit code 0 if OK, 2 on a failed check, 1 if the file is unreadable.
pub fn run(args: CheckSequenceArgs) -> anyhow::Result<ExitCode> {
    let reader = match LogReader::open(&args.path) {
        Ok(reader) => reader,
        Err(error) => {
            eprintln!(
                "error: {} is not a valid bglog file: {error}",
                args.path.display()
            );
            return Ok(ExitCode::FAILURE);
        }
    };
    let sequences = match check(&reader) {
        Ok(sequences) => sequences,
        Err(error) => {
            eprintln!("error: {} is damaged: {error:#}", args.path.display());
            return Ok(ExitCode::FAILURE);
        }
    };
    for s in &sequences {
        match (s.first, s.last) {
            (Some(first), Some(last)) => println!(
                "ch{}: frames {}, first {first}, last {last}, gaps {} (missing {}), duplicates {}, out of order {}, ignored {}",
                s.channel, s.frames, s.gaps, s.missing, s.duplicates, s.out_of_order, s.ignored
            ),
            _ => println!("ch{}: no counter frame (ignored {})", s.channel, s.ignored),
        }
    }
    if sequences.iter().all(ChannelSequence::is_ok) {
        println!("Result: OK");
        Ok(ExitCode::SUCCESS)
    } else {
        println!("Result: FAILED");
        Ok(ExitCode::from(2))
    }
}
