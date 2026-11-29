//! `busgenius info`: summarize a `.bglog` file.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use busgenius_core::{CanFrame, TimestampSource};
use busgenius_logio::{LogEvent, LogReader};
use clap::Args;

/// Options of `busgenius info`.
#[derive(Args)]
pub struct InfoArgs {
    /// Log file to summarize.
    #[arg(value_name = "PATH")]
    path: PathBuf,
}

/// Per-channel statistics gathered while reading the events.
#[derive(Default)]
struct ChannelStats {
    frames: u64,
    lost: u64,
    gaps: u64,
    ids: HashSet<(u32, bool)>,
    bits: u64,
}

/// Estimated number of bits a frame occupies on the bus, or `None` for error frames.
///
/// Classic estimate without bit stuffing: 47 bits of overhead plus 8 bits per data byte
/// for a standard identifier, 67 bits plus 8 per byte for an extended one. The same
/// formula is applied to CAN FD frames, which is a rough approximation (it ignores the
/// faster data phase and the larger CRC). Remote frames count as zero data bytes.
fn frame_bits(frame: &CanFrame) -> Option<u64> {
    if frame.is_error() {
        return None;
    }
    let len = if frame.is_remote() {
        0
    } else {
        frame.len() as u64
    };
    let overhead = if frame.id().is_extended() { 67 } else { 47 };
    Some(overhead + 8 * len)
}

/// Bus load in percent, or `None` when the duration or the bit rate is zero.
fn load_percent(bits: u64, bitrate: u32, duration_us: u64) -> Option<f64> {
    if bitrate == 0 || duration_us == 0 {
        return None;
    }
    let capacity = f64::from(bitrate) * duration_us as f64 / 1e6;
    Some(bits as f64 / capacity * 100.0)
}

fn timestamp_label(source: TimestampSource) -> &'static str {
    match source {
        TimestampSource::Hardware => "hardware",
        TimestampSource::HostMonotonic => "host",
        TimestampSource::HostCoarse => "host-coarse",
    }
}

/// Formats microseconds since the Unix epoch as UTC RFC 3339 with microsecond precision.
fn format_rfc3339_utc(unix_us: i64) -> String {
    let days = unix_us.div_euclid(86_400_000_000);
    let us_of_day = unix_us.rem_euclid(86_400_000_000);
    let (year, month, day) = civil_from_days(days);
    let secs = us_of_day / 1_000_000;
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:06}Z",
        secs / 3600,
        secs / 60 % 60,
        secs % 60,
        us_of_day % 1_000_000
    )
}

/// Converts days since 1970-01-01 to a (year, month, day) civil date in the proleptic
/// Gregorian calendar (Howard Hinnant's `civil_from_days`).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Prints the summary of the log file. Exit code 1 if it cannot be read.
pub fn run(args: InfoArgs) -> anyhow::Result<ExitCode> {
    Ok(summarize(&args.path))
}

fn summarize(path: &Path) -> ExitCode {
    let reader = match LogReader::open(path) {
        Ok(reader) => reader,
        Err(error) => {
            eprintln!(
                "error: {} is not a valid bglog file: {error}",
                path.display()
            );
            return ExitCode::FAILURE;
        }
    };

    let mut stats: BTreeMap<u8, ChannelStats> = BTreeMap::new();
    let mut gaps = 0u64;
    let mut read_error = None;
    for event in reader.events() {
        match event {
            Ok(LogEvent::Frame(frame)) => {
                let entry = stats.entry(frame.channel()).or_default();
                entry.frames += 1;
                // Error frames carry no meaningful identifier and no estimated bits:
                // they are counted as frames but excluded from `ids` and from the load.
                if let Some(bits) = frame_bits(&frame) {
                    entry
                        .ids
                        .insert((frame.id().raw(), frame.id().is_extended()));
                    entry.bits += bits;
                }
            }
            Ok(LogEvent::Gap { channel, lost, .. }) => {
                let entry = stats.entry(channel).or_default();
                entry.lost += u64::from(lost);
                entry.gaps += 1;
                gaps += 1;
            }
            Err(error) => {
                read_error = Some(error);
                break;
            }
        }
    }

    let chunks = reader.chunks();
    let duration_us = match (
        chunks.iter().map(|c| c.ts_min).min(),
        chunks.iter().map(|c| c.ts_max).max(),
    ) {
        (Some(min), Some(max)) => max.saturating_sub(min),
        _ => 0,
    };
    let lost: u64 = stats.values().map(|s| s.lost).sum();

    println!("Format: bglog v1");
    println!(
        "Start: {}",
        format_rfc3339_utc(reader.header().start_unix_us)
    );
    println!(
        "Duration: {}.{:03} s",
        duration_us / 1_000_000,
        duration_us / 1_000 % 1_000
    );
    println!("Frames: {}", reader.total_frames());
    let warning = if lost > 0 { "WARNING " } else { "" };
    println!("{warning}Lost: {lost} ({gaps} gaps)");
    if reader.recovered() {
        println!("Recovered: yes ({} bytes ignored)", reader.ignored_bytes());
    } else {
        println!("Recovered: no");
    }
    for info in &reader.header().channels {
        let empty = ChannelStats::default();
        let channel = stats.get(&info.channel).unwrap_or(&empty);
        let load = load_percent(channel.bits, info.bitrate, duration_us)
            .map_or_else(|| "n/a".to_owned(), |percent| format!("{percent:.1} %"));
        // Flagged like the total: "WARNING " precedes the lost part when frames were lost.
        let channel_warning = if channel.lost > 0 { "WARNING " } else { "" };
        println!(
            "ch{} {}: {} frames, {} ids, load {load}, timestamps {}, {channel_warning}lost {} ({} gaps)",
            info.channel,
            info.name,
            channel.frames,
            channel.ids.len(),
            timestamp_label(info.timestamp_source),
            channel.lost,
            channel.gaps
        );
    }

    if let Some(error) = read_error {
        eprintln!("error: {} is damaged: {error}", path.display());
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_rfc3339_utc_handles_the_epoch() {
        assert_eq!(format_rfc3339_utc(0), "1970-01-01T00:00:00.000000Z");
    }

    #[test]
    fn format_rfc3339_utc_handles_negative_values() {
        assert_eq!(format_rfc3339_utc(-1), "1969-12-31T23:59:59.999999Z");
    }

    #[test]
    fn format_rfc3339_utc_handles_a_leap_day() {
        // 2024-02-29T12:34:56.789012Z
        let unix_us = 1_709_210_096_789_012;
        assert_eq!(format_rfc3339_utc(unix_us), "2024-02-29T12:34:56.789012Z");
    }

    #[test]
    fn format_rfc3339_utc_handles_a_recent_date() {
        // 2026-11-29T20:13:42.123456Z
        let unix_us = 1_795_983_222_123_456;
        assert_eq!(format_rfc3339_utc(unix_us), "2026-11-29T20:13:42.123456Z");
    }

    #[test]
    fn load_percent_is_not_available_without_duration_or_bitrate() {
        assert_eq!(load_percent(100, 500_000, 0), None);
        assert_eq!(load_percent(100, 0, 1_000_000), None);
    }

    #[test]
    fn load_percent_divides_bits_by_capacity() {
        let percent = load_percent(250_000, 500_000, 1_000_000).unwrap();
        assert!((percent - 50.0).abs() < 1e-9);
    }
}
