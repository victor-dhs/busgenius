//! End-to-end tests of `busgenius dump`.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Output, Stdio};

use busgenius_core::{CanFrame, CanId, TimestampSource};
use busgenius_logio::{ChannelInfo, ChunkLimits, LogEvent, LogHeader, LogReader, LogWriter};

fn busgenius() -> Command {
    Command::new(env!("CARGO_BIN_EXE_busgenius"))
}

fn dump(path: &Path) -> Output {
    busgenius().arg("dump").arg(path).output().unwrap()
}

fn record(path: &Path) {
    let output = busgenius()
        .args(["record", "-o"])
        .arg(path)
        .args(["--duration", "1", "--rate", "500"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "record failed");
}

fn header(names: &[&str]) -> LogHeader {
    LogHeader {
        start_unix_us: 0,
        channels: (0u8..)
            .zip(names)
            .map(|(channel, name)| ChannelInfo {
                channel,
                bitrate: 500_000,
                data_bitrate: 0,
                timestamp_source: TimestampSource::Hardware,
                name: (*name).to_owned(),
            })
            .collect(),
    }
}

fn frame(frame: CanFrame, channel: u8, timestamp_us: u64) -> LogEvent {
    LogEvent::Frame(frame.with_channel(channel).with_timestamp_us(timestamp_us))
}

fn std_frame(raw: u16, data: &[u8]) -> CanFrame {
    CanFrame::classic(CanId::standard(raw).unwrap(), data).unwrap()
}

fn write_log(path: &Path, header: &LogHeader, events: &[LogEvent]) {
    let mut writer = LogWriter::create(path, header).unwrap();
    for event in events {
        writer.write(event).unwrap();
    }
    writer.finish().unwrap();
}

#[test]
fn frames_are_printed_in_candump_format() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bglog");
    let extended = CanFrame::classic(CanId::extended(0x18FF_50E5).unwrap(), &[0x01]).unwrap();
    let remote = CanFrame::remote(CanId::standard(0x7DF).unwrap(), 4).unwrap();
    write_log(
        &path,
        &header(&["pcan:usb1", "virtual:1"]),
        &[
            frame(std_frame(0x123, &[0xDE, 0xAD]), 0, 0),
            frame(extended, 1, 1_000_001),
            frame(remote, 0, 2_000_000),
        ],
    );

    let output = dump(&path);

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert_eq!(
        stdout.replace("\r\n", "\n"),
        "(0.000000) pcan:usb1 123#DEAD\n(1.000001) virtual:1 18FF50E5#01\n(2.000000) pcan:usb1 7DF#R4\n"
    );
    assert!(stderr.is_empty(), "{stderr}");
}

#[test]
fn gaps_go_to_stderr_and_keep_stdout_pure() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bglog");
    write_log(
        &path,
        &header(&["pcan:usb1"]),
        &[
            frame(std_frame(0x100, &[1]), 0, 1_000_000),
            LogEvent::Gap {
                channel: 0,
                timestamp_us: 1_500_000,
                lost: 12,
            },
            frame(std_frame(0x101, &[2]), 0, 2_000_000),
        ],
    );

    let output = dump(&path);

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert_eq!(stdout.lines().count(), 2, "{stdout}");
    assert!(stdout.lines().all(|line| line.starts_with('(')), "{stdout}");
    assert!(stderr.contains("12 frames lost at (1.500000)"), "{stderr}");
    assert!(stderr.contains("12 frames lost in 1 gaps"), "{stderr}");
}

#[test]
fn empty_recording_prints_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bglog");
    write_log(&path, &header(&["pcan:usb1"]), &[]);

    let output = dump(&path);

    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty());
}

#[test]
fn missing_or_foreign_files_exit_with_one() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dump(&dir.path().join("missing.bglog"));
    assert_eq!(missing.status.code(), Some(1));
    assert!(!missing.stderr.is_empty());

    let text = dir.path().join("text.bglog");
    std::fs::write(&text, "hello").unwrap();
    let foreign = dump(&text);
    assert_eq!(foreign.status.code(), Some(1));
    assert!(!foreign.stderr.is_empty());
}

#[test]
fn recovered_file_is_dumped_with_a_warning() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bglog");
    record(&path);
    let bytes = std::fs::read(&path).unwrap();
    std::fs::write(&path, &bytes[..bytes.len() - 10]).unwrap();

    let output = dump(&path);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains("recovered file"), "{stderr}");
    assert!(!output.stdout.is_empty());
}

#[test]
fn damaged_file_writes_readable_frames_then_fails() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("corrupt.bglog");
    let limits = ChunkLimits {
        max_payload_bytes: 1,
        ..ChunkLimits::default()
    };
    let mut writer = LogWriter::create_with_limits(&path, &header(&["can0"]), limits).unwrap();
    for i in 0..3u16 {
        writer
            .write(&frame(std_frame(0x100 + i, &[0]), 0, u64::from(i) * 1_000))
            .unwrap();
    }
    writer.finish().unwrap();
    let offset = {
        let reader = LogReader::open(&path).unwrap();
        assert_eq!(reader.chunks().len(), 3);
        usize::try_from(reader.chunks()[1].offset).unwrap()
    };
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[offset + 40] ^= 0xFF; // first payload byte of the middle chunk
    std::fs::write(&path, &bytes).unwrap();

    let output = dump(&path);

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}\n{stderr}");
    assert!(stdout.contains("(0.000000) can0 100#00"), "{stdout}");
    assert!(stderr.contains("is damaged after 1 frames"), "{stderr}");
}

#[test]
fn dump_matches_the_frame_count_of_a_recording() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bglog");
    record(&path);
    let expected = LogReader::open(&path).unwrap().total_frames();

    let output = dump(&path);

    assert_eq!(output.status.code(), Some(0));
    let lines = String::from_utf8_lossy(&output.stdout).lines().count();
    assert_eq!(lines as u64, expected);
}

#[test]
fn closed_stdout_ends_quietly() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bglog");
    record(&path);

    let mut child = busgenius()
        .arg("dump")
        .arg(&path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut first = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut first)
        .unwrap();
    // The reader (and the pipe) is dropped here: dump's next writes fail.
    let output = child.wait_with_output().unwrap();

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(first.starts_with('('), "{first}");
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert!(stderr.is_empty(), "{stderr}");
}

#[test]
fn output_option_writes_the_same_lines_as_stdout() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bglog");
    record(&path);
    let log = dir.path().join("a.log");

    let output = busgenius()
        .arg("dump")
        .arg(&path)
        .arg("-o")
        .arg(&log)
        .output()
        .unwrap();

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert!(output.stdout.is_empty());
    let written = std::fs::read(&log).unwrap();
    assert!(written.starts_with(b"("), "no BOM, plain ASCII");
    assert_eq!(written, dump(&path).stdout);
}

#[test]
fn output_option_refuses_an_existing_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bglog");
    write_log(
        &path,
        &header(&["can0"]),
        &[frame(std_frame(0x1, &[1]), 0, 0)],
    );
    let log = dir.path().join("a.log");
    std::fs::write(&log, b"precious").unwrap();

    let output = busgenius()
        .arg("dump")
        .arg(&path)
        .arg("-o")
        .arg(&log)
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert!(!output.stderr.is_empty());
    assert_eq!(std::fs::read(&log).unwrap(), b"precious");
}

#[test]
fn gap_warning_follows_the_frames_before_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bglog");
    write_log(
        &path,
        &header(&["can0"]),
        &[
            frame(std_frame(0x100, &[1]), 0, 1_000_000),
            LogEvent::Gap {
                channel: 0,
                timestamp_us: 1_500_000,
                lost: 3,
            },
            frame(std_frame(0x101, &[2]), 0, 2_000_000),
        ],
    );
    // stdout and stderr share one file, as in a terminal.
    let combined = dir.path().join("combined.txt");
    let file = std::fs::File::create(&combined).unwrap();
    let status = busgenius()
        .arg("dump")
        .arg(&path)
        .stdout(file.try_clone().unwrap())
        .stderr(file)
        .status()
        .unwrap();

    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&combined).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[0].starts_with("(1.000000)"), "{text}");
    assert!(lines[1].contains("3 frames lost at (1.500000)"), "{text}");
    assert!(lines[2].starts_with("(2.000000)"), "{text}");
}
