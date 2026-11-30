//! End-to-end tests of `busgenius check-sequence`.

use std::path::Path;
use std::process::{Command, Output};

use busgenius_core::{CanFrame, CanId, TimestampSource};
use busgenius_logio::{ChannelInfo, LogEvent, LogHeader, LogWriter};

fn busgenius() -> Command {
    Command::new(env!("CARGO_BIN_EXE_busgenius"))
}

fn check(path: &Path) -> Output {
    busgenius()
        .arg("check-sequence")
        .arg(path)
        .output()
        .unwrap()
}

fn counter(channel: u8, value: u64, ts: u64) -> LogEvent {
    LogEvent::Frame(
        CanFrame::classic(CanId::standard(0x100).unwrap(), &value.to_le_bytes())
            .unwrap()
            .with_channel(channel)
            .with_timestamp_us(ts),
    )
}

fn write_log_events(path: &Path, channels: u8, events: &[LogEvent]) {
    let header = LogHeader {
        start_unix_us: 0,
        channels: (0..channels)
            .map(|channel| ChannelInfo {
                channel,
                bitrate: 500_000,
                data_bitrate: 0,
                timestamp_source: TimestampSource::Hardware,
                name: format!("can{channel}"),
            })
            .collect(),
    };
    let mut writer = LogWriter::create(path, &header).unwrap();
    for event in events {
        writer.write(event).unwrap();
    }
    writer.finish().unwrap();
}

/// One log with `(channel, counters)` per entry; the header declares `channels` channels.
fn write_log(path: &Path, channels: u8, data: &[(u8, &[u64])]) {
    let mut events = Vec::new();
    let mut ts = 0;
    for (channel, counters) in data {
        for value in *counters {
            ts += 10;
            events.push(counter(*channel, *value, ts));
        }
    }
    write_log_events(path, channels, &events);
}

fn run(channels: u8, data: &[(u8, &[u64])]) -> (Option<i32>, String) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.bglog");
    write_log(&path, channels, data);
    let out = check(&path);
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

#[test]
fn perfect_sequences_pass() {
    let a: Vec<u64> = (100..200).collect();
    let b: Vec<u64> = (0..50).collect();
    let (code, stdout) = run(2, &[(0, &a), (1, &b)]);
    assert_eq!(code, Some(0), "{stdout}");
    assert!(
        stdout.contains("ch0: frames 100, first 100, last 199"),
        "{stdout}"
    );
    assert!(
        stdout.contains("ch1: frames 50, first 0, last 49"),
        "{stdout}"
    );
    assert!(stdout.contains("Result: OK"), "{stdout}");
}

#[test]
fn gap_is_reported_with_its_size() {
    let (code, stdout) = run(1, &[(0, &[0, 1, 2, 5, 6])]);
    assert_eq!(code, Some(2), "{stdout}");
    assert!(stdout.contains("gaps 1 (missing 2)"), "{stdout}");
    assert!(stdout.contains("Result: FAILED"), "{stdout}");
}

#[test]
fn duplicate_and_out_of_order_are_reported() {
    let (code, stdout) = run(1, &[(0, &[0, 1, 1, 2, 0, 3])]);
    assert_eq!(code, Some(2), "{stdout}");
    assert!(stdout.contains("duplicates 1"), "{stdout}");
    assert!(stdout.contains("out of order 1"), "{stdout}");
}

#[test]
fn non_counter_frames_are_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.bglog");
    let id = CanId::standard(0x200).unwrap();
    let events = vec![
        counter(0, 0, 10),
        counter(0, 1, 20),
        LogEvent::Frame(
            CanFrame::classic(id, &[1, 2, 3, 4])
                .unwrap()
                .with_timestamp_us(30),
        ),
        LogEvent::Frame(CanFrame::error(0).with_timestamp_us(40)),
        LogEvent::Frame(CanFrame::remote(id, 8).unwrap().with_timestamp_us(50)),
        counter(0, 2, 60),
    ];
    write_log_events(&path, 1, &events);
    let out = check(&path);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("ignored 3"), "{stdout}");
    assert!(stdout.contains("frames 3"), "{stdout}");
}

#[test]
fn channel_without_counter_frames_fails() {
    let (code, stdout) = run(2, &[(0, &[0, 1, 2])]);
    assert_eq!(code, Some(2), "{stdout}");
    assert!(stdout.contains("ch1: no counter frame"), "{stdout}");
    assert!(stdout.contains("Result: FAILED"), "{stdout}");
}

#[test]
fn unreadable_file_exits_with_one() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t.txt");
    std::fs::write(&path, "not a bglog").unwrap();
    let out = check(&path);
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn virtual_recording_passes_check_sequence() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v.bglog");
    let rec = busgenius()
        .args(["record", "-o"])
        .arg(&path)
        .args(["--duration", "1", "--rate", "500"])
        .output()
        .unwrap();
    assert_eq!(rec.status.code(), Some(0), "record failed");
    let out = check(&path);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("Result: OK"), "{stdout}");
}
