//! Writing and nominal reading of native log files.

use std::time::Duration;

use busgenius_core::{CanFrame, CanId, TimestampSource};
use busgenius_logio::{
    ChannelInfo, ChunkLimits, LogError, LogEvent, LogHeader, LogReader, LogWriter,
};

fn header() -> LogHeader {
    LogHeader {
        start_unix_us: 1_700_000_000_000_000,
        channels: vec![
            ChannelInfo {
                channel: 0,
                bitrate: 500_000,
                data_bitrate: 0,
                timestamp_source: TimestampSource::Hardware,
                name: "virtual:0".to_string(),
            },
            ChannelInfo {
                channel: 1,
                bitrate: 1_000_000,
                data_bitrate: 2_000_000,
                timestamp_source: TimestampSource::HostMonotonic,
                name: "virtual:1".to_string(),
            },
        ],
    }
}

fn frame(channel: u8, ts: u64, n: u32) -> CanFrame {
    CanFrame::classic(
        CanId::standard((n & 0x7FF) as u16).unwrap(),
        &n.to_le_bytes().repeat(2),
    )
    .unwrap()
    .with_channel(channel)
    .with_timestamp_us(ts)
}

#[test]
fn written_events_are_read_back_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bglog");
    let mut writer = LogWriter::create(&path, &header()).unwrap();
    let mut expected = Vec::new();
    for n in 0..10_000u32 {
        let event = LogEvent::Frame(frame((n % 2) as u8, u64::from(n) * 10, n));
        writer.write(&event).unwrap();
        expected.push(event);
        if n == 5_000 {
            let gap = LogEvent::Gap {
                channel: 1,
                timestamp_us: 50_005,
                lost: 7,
            };
            writer.write(&gap).unwrap();
            expected.push(gap);
        }
    }
    let summary = writer.finish().unwrap();
    assert_eq!(summary.frames, 10_000);
    assert_eq!(summary.lost, 7);
    assert_eq!(summary.bytes, std::fs::metadata(&path).unwrap().len());

    let reader = LogReader::open(&path).unwrap();
    let read: Vec<LogEvent> = reader.events().collect::<Result<_, _>>().unwrap();
    assert_eq!(read, expected);
    assert!(!reader.recovered());
    assert_eq!(reader.ignored_bytes(), 0);
    assert_eq!(reader.total_frames(), 10_000);
    assert_eq!(reader.total_lost(), 7);
    assert_eq!(reader.frames().count(), 10_000);
    assert_eq!(reader.chunks().len(), summary.chunks as usize);
}

#[test]
fn header_is_read_back_exactly() {
    let dir = tempfile::tempdir().unwrap();
    for start in [-1_234_567_i64, 1_700_000_000_123_456] {
        let path = dir.path().join(format!("h{start}.bglog"));
        let mut header = header();
        header.start_unix_us = start;
        header.channels[1].timestamp_source = TimestampSource::HostCoarse;
        header.channels[1].name = "câble é→ü".to_string();
        LogWriter::create(&path, &header).unwrap().finish().unwrap();
        assert_eq!(LogReader::open(&path).unwrap().header(), &header);
    }
}

#[test]
fn long_channel_name_is_truncated_on_a_utf8_boundary() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("n.bglog");
    let mut header = header();
    header.channels[0].name = "é".repeat(200); // 400 bytes
    LogWriter::create(&path, &header).unwrap().finish().unwrap();
    let reader = LogReader::open(&path).unwrap();
    assert_eq!(reader.header().channels[0].name, "é".repeat(127));
}

#[test]
fn chunks_close_at_64_kib() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("c.bglog");
    // Only the size limit may close a chunk here, whatever the speed of the machine.
    let limits = ChunkLimits {
        max_age: Duration::MAX,
        ..ChunkLimits::default()
    };
    assert_eq!(limits.max_payload_bytes, 64 * 1024);
    let mut writer = LogWriter::create_with_limits(&path, &header(), limits).unwrap();
    for n in 0..10_000u32 {
        writer
            .write(&LogEvent::Frame(frame(0, u64::from(n), n)))
            .unwrap();
    }
    writer.finish().unwrap();
    let reader = LogReader::open(&path).unwrap();
    assert_eq!(reader.chunks().len(), 4);
    assert!(reader.chunks().iter().all(|c| c.frame_count > 0));
    let total: u32 = reader.chunks().iter().map(|c| c.frame_count).sum();
    assert_eq!(total, 10_000);
}

#[test]
fn chunk_index_bounds_follow_non_monotonic_timestamps() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t.bglog");
    let mut writer = LogWriter::create(&path, &header()).unwrap();
    writer.write(&LogEvent::Frame(frame(0, 1000, 1))).unwrap();
    writer.write(&LogEvent::Frame(frame(1, 500, 2))).unwrap();
    writer.write(&LogEvent::Frame(frame(0, 1500, 3))).unwrap();
    writer.finish().unwrap();
    let reader = LogReader::open(&path).unwrap();
    assert_eq!(reader.chunks()[0].ts_min, 500);
    assert_eq!(reader.chunks()[0].ts_max, 1500);
}

#[test]
fn gap_timestamps_count_for_chunk_bounds() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("g.bglog");
    let mut writer = LogWriter::create(&path, &header()).unwrap();
    writer.write(&LogEvent::Frame(frame(0, 1000, 1))).unwrap();
    writer.write_gap(0, 2000, 3).unwrap();
    writer.finish().unwrap();
    let reader = LogReader::open(&path).unwrap();
    assert_eq!(reader.chunks()[0].ts_max, 2000);
    assert_eq!(reader.chunks()[0].frame_count, 1);
}

#[test]
fn low_traffic_chunk_is_flushed_after_max_age() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("l.bglog");
    let limits = ChunkLimits {
        max_age: Duration::from_millis(500),
        ..ChunkLimits::default()
    };
    let mut writer = LogWriter::create_with_limits(&path, &header(), limits).unwrap();
    let header_len = std::fs::metadata(&path).unwrap().len();
    // The "nothing written before the age is reached" check was dropped: it depended on
    // the time between `write` and `poll`, which is not bounded on a loaded machine.
    writer.write(&LogEvent::Frame(frame(0, 1, 1))).unwrap();
    std::thread::sleep(Duration::from_millis(700));
    writer.poll().unwrap();
    let size = std::fs::metadata(&path).unwrap().len();
    assert!(size > header_len);
    // No finish: dropping the writer must not add anything.
    drop(writer);
    assert_eq!(std::fs::metadata(&path).unwrap().len(), size);
}

#[test]
fn empty_recording_is_valid() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("e.bglog");
    LogWriter::create(&path, &header())
        .unwrap()
        .finish()
        .unwrap();
    let reader = LogReader::open(&path).unwrap();
    assert!(reader.chunks().is_empty());
    assert_eq!(reader.total_frames(), 0);
    assert_eq!(reader.events().count(), 0);
}

#[test]
fn large_gap_is_split_into_u32_markers() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("big.bglog");
    let mut writer = LogWriter::create(&path, &header()).unwrap();
    writer.write_gap(0, 10, u64::from(u32::MAX) + 5).unwrap();
    writer.finish().unwrap();
    let reader = LogReader::open(&path).unwrap();
    let events: Vec<LogEvent> = reader.events().collect::<Result<_, _>>().unwrap();
    assert_eq!(events.len(), 2);
    assert!(events.iter().all(|e| matches!(e, LogEvent::Gap { .. })));
    assert_eq!(reader.total_lost(), u64::from(u32::MAX) + 5);
}

#[test]
fn existing_file_is_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.bglog");
    std::fs::write(&path, b"precious").unwrap();
    let result = LogWriter::create(&path, &header());
    assert!(matches!(result, Err(LogError::AlreadyExists(_))));
    assert_eq!(std::fs::read(&path).unwrap(), b"precious");
}

#[test]
fn foreign_and_unknown_version_files_are_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("f.bglog");
    std::fs::write(&path, b"hello world, this is not a log").unwrap();
    assert!(matches!(LogReader::open(&path), Err(LogError::BadMagic)));

    let good = dir.path().join("g.bglog");
    LogWriter::create(&good, &header())
        .unwrap()
        .finish()
        .unwrap();
    let mut bytes = std::fs::read(&good).unwrap();
    bytes[8] = 9;
    std::fs::write(&path, &bytes).unwrap();
    assert!(matches!(
        LogReader::open(&path),
        Err(LogError::UnsupportedVersion(9))
    ));
}

#[test]
fn corrupt_chunk_with_valid_footer_is_an_explicit_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("k.bglog");
    let mut writer = LogWriter::create(&path, &header()).unwrap();
    writer.write(&LogEvent::Frame(frame(0, 1, 1))).unwrap();
    writer.finish().unwrap();
    let reader = LogReader::open(&path).unwrap();
    let offset = reader.chunks()[0].offset as usize;
    drop(reader);
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[offset + 41] ^= 0xFF;
    std::fs::write(&path, &bytes).unwrap();
    let reader = LogReader::open(&path).unwrap();
    assert!(
        reader
            .events()
            .any(|e| matches!(e, Err(LogError::Corrupt { .. })))
    );
}
