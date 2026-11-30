//! `busgenius dump`: print the frames of a `.bglog` file in candump log format.

use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use busgenius_core::{CanFrame, FrameFlags};
use busgenius_logio::{LogError, LogEvent, LogHeader, LogReader};
use clap::Args;

/// Options of `busgenius dump`.
#[derive(Args)]
pub struct DumpArgs {
    /// Log file to print.
    #[arg(value_name = "PATH")]
    path: PathBuf,
    /// Write the frames to this new file instead of stdout (plain ASCII, `\n` line ends,
    /// unlike a PowerShell 5.1 `>` redirection, which writes UTF-16); an existing file is
    /// never overwritten.
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,
}

/// How reading the log ended, once every readable frame has been written.
enum Outcome {
    /// Every event was read.
    Complete { lost: u64, gaps: u64 },
    /// A damaged chunk stopped the reading after `frames` frames.
    Damaged { frames: u64, error: LogError },
}

/// Prints the frames on stdout in candump log format, and warnings on stderr.
///
/// Exit code 0 when the whole file was read (even with lost frames or in recovered mode),
/// 1 when it cannot be opened or is damaged. A reader closing stdout early (`| more`)
/// ends the command quietly with code 0.
pub fn run(args: DumpArgs) -> anyhow::Result<ExitCode> {
    let path = &args.path;
    let reader = match LogReader::open(path) {
        Ok(reader) => reader,
        Err(error) => {
            eprintln!(
                "error: {} is not a valid bglog file: {error}",
                path.display()
            );
            return Ok(ExitCode::FAILURE);
        }
    };
    if reader.recovered() {
        eprintln!(
            "warning: recovered file ({} bytes ignored at the end)",
            reader.ignored_bytes()
        );
    }

    let sink: Box<dyn Write> = match &args.output {
        Some(output) => match File::create_new(output) {
            Ok(file) => Box::new(file),
            Err(error) => {
                eprintln!("error: cannot create {}: {error}", output.display());
                return Ok(ExitCode::FAILURE);
            }
        },
        None => Box::new(io::stdout().lock()),
    };
    let mut out = BufWriter::new(sink);
    let outcome = match write_events(&reader, &mut out).and_then(|outcome| {
        out.flush()?;
        Ok(outcome)
    }) {
        Ok(outcome) => outcome,
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => return Ok(ExitCode::SUCCESS),
        Err(error) => return Err(anyhow::Error::new(error).context("writing the frames")),
    };

    Ok(match outcome {
        Outcome::Complete { lost, gaps } => {
            if lost > 0 {
                eprintln!("warning: {lost} frames lost in {gaps} gaps");
            }
            ExitCode::SUCCESS
        }
        Outcome::Damaged { frames, error } => {
            eprintln!(
                "error: {} is damaged after {frames} frames: {error}",
                path.display()
            );
            ExitCode::FAILURE
        }
    })
}

/// Writes every frame of `reader` to `out` and reports gap markers on stderr.
fn write_events(reader: &LogReader, out: &mut impl Write) -> io::Result<Outcome> {
    let names: Vec<String> = (0..=u8::MAX)
        .map(|channel| interface_name(reader.header(), channel))
        .collect();
    let (mut frames, mut lost, mut gaps) = (0u64, 0u64, 0u64);
    for event in reader.events() {
        match event {
            Ok(LogEvent::Frame(frame)) => {
                let interface = &names[usize::from(frame.channel())];
                writeln!(out, "{}", format_line(&frame, interface))?;
                frames += 1;
            }
            Ok(LogEvent::Gap {
                channel,
                timestamp_us,
                lost: count,
            }) => {
                // Frames before the gap first, so a terminal shows the warning in place.
                out.flush()?;
                eprintln!(
                    "warning: ch{channel} ({}): {count} frames lost at {}",
                    names[usize::from(channel)],
                    format_timestamp(timestamp_us)
                );
                lost += u64::from(count);
                gaps += 1;
            }
            Err(error) => return Ok(Outcome::Damaged { frames, error }),
        }
    }
    Ok(Outcome::Complete { lost, gaps })
}

/// How SocketCAN (and so candump) writes an error frame: `CAN_ERR_FLAG` in the identifier
/// and 8 data bytes. The exact error class is unknown here; the generic bus-error class
/// (`CAN_ERR_BUSERROR`, 0x80) is used because readers such as python-can only recognize an
/// error frame when it is set (and write it themselves).
const ERROR_FRAME: &str = "20000080#0000000000000000";

/// `(<seconds>.<microseconds>)`, relative to the session start.
fn format_timestamp(timestamp_us: u64) -> String {
    format!(
        "({}.{:06})",
        timestamp_us / 1_000_000,
        timestamp_us % 1_000_000
    )
}

/// The frame part of a candump log line (`123#DEADBEEF`), uppercase hexadecimal.
fn format_frame(frame: &CanFrame) -> String {
    if frame.is_error() {
        return ERROR_FRAME.to_owned();
    }
    let id = frame.id();
    let mut text = if id.is_extended() {
        format!("{:08X}", id.raw())
    } else {
        format!("{:03X}", id.raw())
    };
    if frame.is_remote() {
        text.push_str("#R");
        if frame.dlc() != 0 {
            let _ = write!(text, "{:X}", frame.dlc());
        }
        return text;
    }
    if frame.is_fd() {
        let mut flags = 0;
        if frame.flags().contains(FrameFlags::BRS) {
            flags |= 1;
        }
        if frame.is_esi() {
            flags |= 2;
        }
        let _ = write!(text, "##{flags:X}");
    } else {
        text.push('#');
    }
    for byte in frame.data() {
        let _ = write!(text, "{byte:02X}");
    }
    text
}

/// Name of `channel` in `header`, usable as a candump interface field: whitespace becomes
/// `_`; a channel missing from the header, or with an empty name, is `ch<N>`.
fn interface_name(header: &LogHeader, channel: u8) -> String {
    header
        .channels
        .iter()
        .find(|info| info.channel == channel && !info.name.is_empty())
        .map_or_else(
            || format!("ch{channel}"),
            |info| {
                info.name
                    .chars()
                    .map(|c| if c.is_whitespace() { '_' } else { c })
                    .collect()
            },
        )
}

/// One candump log line, without the line terminator.
fn format_line(frame: &CanFrame, interface: &str) -> String {
    format!(
        "{} {interface} {}",
        format_timestamp(frame.timestamp_us()),
        format_frame(frame)
    )
}

#[cfg(test)]
mod tests {
    use busgenius_core::{CanFrame, CanId, TimestampSource};
    use busgenius_logio::{ChannelInfo, LogHeader};

    use super::{format_frame, format_line, format_timestamp, interface_name};

    fn std(raw: u16) -> CanId {
        CanId::standard(raw).unwrap()
    }

    fn ext(raw: u32) -> CanId {
        CanId::extended(raw).unwrap()
    }

    fn classic(id: CanId, data: &[u8]) -> CanFrame {
        CanFrame::classic(id, data).unwrap()
    }

    fn header_with(channels: &[(u8, &str)]) -> LogHeader {
        LogHeader {
            start_unix_us: 0,
            channels: channels
                .iter()
                .map(|&(channel, name)| ChannelInfo {
                    channel,
                    bitrate: 500_000,
                    data_bitrate: 0,
                    timestamp_source: TimestampSource::Hardware,
                    name: name.to_owned(),
                })
                .collect(),
        }
    }

    #[test]
    fn timestamps_are_seconds_with_six_decimals() {
        assert_eq!(format_timestamp(0), "(0.000000)");
        assert_eq!(format_timestamp(999_999), "(0.999999)");
        assert_eq!(format_timestamp(1_000_000), "(1.000000)");
        assert_eq!(format_timestamp(3_600_000_001), "(3600.000001)");
    }

    #[test]
    fn classic_frames() {
        assert_eq!(
            format_frame(&classic(std(0x123), &[0xDE, 0xAD, 0xBE, 0xEF])),
            "123#DEADBEEF"
        );
        assert_eq!(format_frame(&classic(std(0x7), &[])), "007#");
        assert_eq!(
            format_frame(&classic(ext(0x18FF_50E5), &[1, 2, 3, 4, 5, 6, 7, 8])),
            "18FF50E5#0102030405060708"
        );
        assert_eq!(format_frame(&classic(ext(0x1), &[0xab])), "00000001#AB");
    }

    #[test]
    fn remote_frames() {
        assert_eq!(
            format_frame(&CanFrame::remote(std(0x7DF), 0).unwrap()),
            "7DF#R"
        );
        assert_eq!(
            format_frame(&CanFrame::remote(std(0x7DF), 4).unwrap()),
            "7DF#R4"
        );
        assert_eq!(
            format_frame(&CanFrame::remote(ext(0x01AB_CDEF), 8).unwrap()),
            "01ABCDEF#R8"
        );
    }

    #[test]
    fn fd_frames_carry_a_flags_digit() {
        let data = [0x11; 12];
        let payload = "11".repeat(12);
        assert_eq!(
            format_frame(&CanFrame::fd(std(0x123), &data, false).unwrap()),
            format!("123##0{payload}")
        );
        assert_eq!(
            format_frame(&CanFrame::fd(std(0x123), &data, true).unwrap()),
            format!("123##1{payload}")
        );
        assert_eq!(
            format_frame(
                &CanFrame::fd(std(0x123), &data, true)
                    .unwrap()
                    .with_esi(true)
                    .unwrap()
            ),
            format!("123##3{payload}")
        );
    }

    #[test]
    fn error_frames_use_the_socketcan_bus_error_id() {
        assert_eq!(
            format_frame(&CanFrame::error(0)),
            "20000080#0000000000000000"
        );
    }

    #[test]
    fn lines_join_timestamp_interface_and_frame() {
        let frame = classic(std(0x123), &[0x01]).with_timestamp_us(12_034_567);
        assert_eq!(
            format_line(&frame, "pcan:usb1"),
            "(12.034567) pcan:usb1 123#01"
        );
    }

    #[test]
    fn interface_names_are_made_safe() {
        let header = header_with(&[(0, "pcan:usb1"), (1, "my bus\t2"), (2, "")]);
        assert_eq!(interface_name(&header, 0), "pcan:usb1");
        assert_eq!(interface_name(&header, 1), "my_bus_2");
        assert_eq!(interface_name(&header, 2), "ch2");
        assert_eq!(interface_name(&header, 7), "ch7");
    }
}
