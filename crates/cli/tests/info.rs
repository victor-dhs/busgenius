//! End-to-end tests of `busgenius info`.

use std::path::Path;
use std::process::{Command, Output};

use busgenius_core::{CanFrame, CanId, TimestampSource};
use busgenius_logio::{ChannelInfo, ChunkLimits, LogEvent, LogHeader, LogReader, LogWriter};

fn busgenius() -> Command {
    Command::new(env!("CARGO_BIN_EXE_busgenius"))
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

fn info(path: &Path) -> Output {
    busgenius().arg("info").arg(path).output().unwrap()
}

#[test]
fn info_summarizes_a_recording() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bglog");
    record(&path);

    let output = info(&path);

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    for expected in [
        "Format: bglog v1",
        "Start: 20",
        "Duration: ",
        "Frames: ",
        "Lost: 0 (0 gaps)",
        "Recovered: no",
        "ch0 virtual:0: ",
        "ch1 virtual:1: ",
        "timestamps hardware, lost 0 (0 gaps)",
    ] {
        assert!(
            stdout.contains(expected),
            "missing {expected:?} in\n{stdout}"
        );
    }
    assert!(!stdout.contains("WARNING"), "{stdout}");
}

#[test]
fn info_reports_a_recovered_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bglog");
    record(&path);
    let bytes = std::fs::read(&path).unwrap();
    std::fs::write(&path, &bytes[..bytes.len() - 10]).unwrap();

    let output = info(&path);

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("Recovered: yes ("), "{stdout}");
    assert!(stdout.contains("bytes ignored)"), "{stdout}");
}

#[test]
fn info_rejects_a_non_log_file() {
    let dir = tempfile::tempdir().unwrap();
    for (name, content) in [
        ("text.bglog", &b"hello, this is not a log"[..]),
        ("empty.bglog", b""),
    ] {
        let path = dir.path().join(name);
        std::fs::write(&path, content).unwrap();

        let output = info(&path);

        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{name}: {stderr}");
        assert!(
            stderr.starts_with("error: ") && stderr.contains("is not a valid bglog file: "),
            "{name}: {stderr}"
        );
        assert!(!stderr.contains("panicked"), "{name}: {stderr}");
    }
}

#[test]
fn info_rejects_a_missing_file() {
    let dir = tempfile::tempdir().unwrap();

    let output = info(&dir.path().join("nope.bglog"));

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("is not a valid bglog file"), "{stderr}");
}

#[test]
fn info_handles_an_empty_recording() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("empty.bglog");
    let header = LogHeader {
        start_unix_us: 0,
        channels: vec![ChannelInfo {
            channel: 0,
            bitrate: 500_000,
            data_bitrate: 0,
            timestamp_source: TimestampSource::HostCoarse,
            name: "can0".to_owned(),
        }],
    };
    LogWriter::create(&path, &header).unwrap().finish().unwrap();

    let output = info(&path);

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("Start: 1970-01-01T00:00:00.000000Z"),
        "{stdout}"
    );
    assert!(stdout.contains("Frames: 0"), "{stdout}");
    assert!(stdout.contains("Duration: 0.000 s"), "{stdout}");
    assert!(
        stdout.contains(
            "ch0 can0: 0 frames, 0 ids, load n/a, timestamps host-coarse, lost 0 (0 gaps)"
        ),
        "{stdout}"
    );
}

fn header(bitrate: u32) -> LogHeader {
    LogHeader {
        start_unix_us: 0,
        channels: vec![ChannelInfo {
            channel: 0,
            bitrate,
            data_bitrate: 0,
            timestamp_source: TimestampSource::Hardware,
            name: "can0".to_owned(),
        }],
    }
}

fn frame(id: CanId, len: usize, timestamp_us: u64) -> LogEvent {
    LogEvent::Frame(
        CanFrame::classic(id, &vec![0; len])
            .unwrap()
            .with_timestamp_us(timestamp_us),
    )
}

#[test]
fn info_highlights_lost_frames() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("gaps.bglog");
    let mut writer = LogWriter::create(&path, &header(500_000)).unwrap();
    writer.write_gap(0, 1_000, 3).unwrap();
    writer.write_gap(0, 2_000, 2).unwrap();
    writer.finish().unwrap();

    let output = info(&path);

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("WARNING Lost: 5 (2 gaps)"), "{stdout}");
    assert!(
        stdout.contains(
            "ch0 can0: 0 frames, 0 ids, load 0.0 %, timestamps hardware, WARNING lost 5 (2 gaps)"
        ),
        "{stdout}"
    );
}

#[test]
fn info_computes_duration_ids_and_load_from_known_frames() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("known.bglog");
    // 1000 bit/s channel: 2 x (47 + 64) + (67 + 0) = 289 bits over 1 s = 28.9 %.
    let mut writer = LogWriter::create(&path, &header(1_000)).unwrap();
    writer
        .write(&frame(CanId::standard(0x100).unwrap(), 8, 0))
        .unwrap();
    writer
        .write(&frame(CanId::standard(0x100).unwrap(), 8, 500_000))
        .unwrap();
    writer
        .write(&frame(CanId::extended(0x100).unwrap(), 0, 1_000_000))
        .unwrap();
    writer.finish().unwrap();

    let output = info(&path);

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("Duration: 1.000 s"), "{stdout}");
    assert!(stdout.contains("Frames: 3"), "{stdout}");
    assert!(
        stdout.contains(
            "ch0 can0: 3 frames, 2 ids, load 28.9 %, timestamps hardware, lost 0 (0 gaps)"
        ),
        "{stdout}"
    );
}

#[test]
fn info_reports_a_corrupt_chunk_after_a_partial_summary() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("corrupt.bglog");
    let limits = ChunkLimits {
        max_payload_bytes: 1,
        ..ChunkLimits::default()
    };
    let mut writer = LogWriter::create_with_limits(&path, &header(500_000), limits).unwrap();
    for i in 0..3 {
        writer
            .write(&frame(
                CanId::standard(0x100 + i).unwrap(),
                1,
                u64::from(i) * 1_000,
            ))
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

    let output = info(&path);

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}\n{stderr}");
    assert!(stdout.contains("Format: bglog v1"), "{stdout}");
    assert!(stdout.contains("ch0 can0: 1 frames"), "{stdout}");
    assert!(stderr.contains("error: "), "{stderr}");
}
