//! Recovered mode and corruption handling of native log files.

use std::path::Path;
use std::time::Duration;

use busgenius_core::{CanFrame, CanId, TimestampSource};
use busgenius_logio::{
    ChannelInfo, ChunkLimits, LogError, LogEvent, LogHeader, LogReader, LogWriter,
};

fn header() -> LogHeader {
    LogHeader {
        start_unix_us: 1_700_000_000_000_000,
        channels: vec![ChannelInfo {
            channel: 0,
            bitrate: 500_000,
            data_bitrate: 0,
            timestamp_source: TimestampSource::Hardware,
            name: "virtual:0".to_string(),
        }],
    }
}

fn frame(n: u32) -> CanFrame {
    CanFrame::classic(
        CanId::standard((n & 0x7FF) as u16).unwrap(),
        &n.to_le_bytes().repeat(2),
    )
    .unwrap()
    .with_channel(0)
    .with_timestamp_us(u64::from(n) * 10)
}

fn small_chunks() -> ChunkLimits {
    ChunkLimits {
        max_payload_bytes: 1024,
        max_age: Duration::from_secs(3600),
    }
}

/// Writes `count` frames (with a gap of 3 after frame 20) and finishes the file.
fn write_finished(path: &Path, count: u32) {
    let mut writer = LogWriter::create_with_limits(path, &header(), small_chunks()).unwrap();
    for n in 0..count {
        writer.write(&LogEvent::Frame(frame(n))).unwrap();
        if n == 20 {
            writer.write_gap(0, 205, 3).unwrap();
        }
    }
    writer.finish().unwrap();
}

#[test]
fn truncated_file_is_recovered_at_every_cut() {
    let dir = tempfile::tempdir().unwrap();
    let full_path = dir.path().join("full.bglog");
    write_finished(&full_path, 200);
    let bytes = std::fs::read(&full_path).unwrap();
    let full = LogReader::open(&full_path).unwrap();
    let chunks: Vec<_> = full.chunks().to_vec();
    assert!(
        chunks.len() >= 5,
        "need several chunks, got {}",
        chunks.len()
    );
    let all_frames: Vec<CanFrame> = full.frames().collect::<Result<_, _>>().unwrap();
    let header_len = chunks[0].offset;
    // End of chunk i is the start of chunk i + 1; the last one ends where the index starts.
    let index_len = 4 + 28 * chunks.len() as u64;
    let mut ends: Vec<u64> = chunks.iter().skip(1).map(|c| c.offset).collect();
    ends.push(bytes.len() as u64 - 36 - index_len);

    let cut_path = dir.path().join("cut.bglog");
    // Every 7th cut, plus every cut within 2 bytes of a chunk end and of the index start
    // (a step of 1 takes about 70 s in debug on Windows).
    let near_end = |cut: u64| ends.iter().any(|&end| cut.abs_diff(end) <= 2);
    for cut in header_len..bytes.len() as u64 {
        if (cut - header_len) % 7 != 0 && !near_end(cut) && cut + 40 < bytes.len() as u64 {
            continue;
        }
        std::fs::write(&cut_path, &bytes[..cut as usize]).unwrap();
        let reader = LogReader::open(&cut_path).unwrap();
        let complete = ends.iter().filter(|&&end| end <= cut).count();
        let expected_frames: usize = chunks[..complete]
            .iter()
            .map(|c| c.frame_count as usize)
            .sum();
        let last_end = if complete == 0 {
            header_len
        } else {
            ends[complete - 1]
        };
        assert!(reader.recovered(), "cut {cut}");
        assert_eq!(reader.chunks().len(), complete, "cut {cut}");
        assert_eq!(reader.ignored_bytes(), cut - last_end, "cut {cut}");
        assert_eq!(reader.total_frames(), expected_frames as u64, "cut {cut}");
        let frames: Vec<CanFrame> = reader.frames().collect::<Result<_, _>>().unwrap();
        assert_eq!(frames, all_frames[..expected_frames], "cut {cut}");
    }
}

#[test]
fn recovered_totals_include_gap_markers() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("gap.bglog");
    write_finished(&path, 200);
    let bytes = std::fs::read(&path).unwrap();
    let cut_path = dir.path().join("cut.bglog");
    std::fs::write(&cut_path, &bytes[..bytes.len() - 1]).unwrap();
    let reader = LogReader::open(&cut_path).unwrap();
    assert!(reader.recovered());
    assert_eq!(reader.total_lost(), 3);
    assert_eq!(reader.total_frames(), 200);
}

#[test]
fn file_killed_before_finish_is_recovered() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("killed.bglog");
    let limits = ChunkLimits {
        max_payload_bytes: 64 * 1024,
        max_age: Duration::ZERO,
    };
    let mut writer = LogWriter::create_with_limits(&path, &header(), limits).unwrap();
    for n in 0..50 {
        writer.write(&LogEvent::Frame(frame(n))).unwrap();
    }
    writer.poll().unwrap();
    drop(writer);

    let reader = LogReader::open(&path).unwrap();
    assert!(reader.recovered());
    assert_eq!(reader.ignored_bytes(), 0);
    assert_eq!(reader.total_frames(), 50);
    let frames: Vec<CanFrame> = reader.frames().collect::<Result<_, _>>().unwrap();
    assert_eq!(frames, (0..50).map(frame).collect::<Vec<_>>());
}

#[test]
fn recovery_never_modifies_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bglog");
    write_finished(&path, 100);
    let mut bytes = std::fs::read(&path).unwrap();
    bytes.truncate(bytes.len() - 10);
    std::fs::write(&path, &bytes).unwrap();
    let reader = LogReader::open(&path).unwrap();
    assert!(reader.recovered());
    assert_eq!(reader.frames().count(), reader.total_frames() as usize);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
}

#[test]
fn bad_crc_in_last_chunk_drops_only_that_chunk() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bglog");
    write_finished(&path, 200);
    let full = LogReader::open(&path).unwrap();
    let n = full.chunks().len();
    let last = *full.chunks().last().unwrap();
    let kept: u64 = full.chunks()[..n - 1]
        .iter()
        .map(|c| u64::from(c.frame_count))
        .sum();
    let mut bytes = std::fs::read(&path).unwrap();
    // Remove the index and footer (crash shape), then flip a payload byte of the last chunk.
    let index_len = 4 + 28 * n;
    bytes.truncate(bytes.len() - 36 - index_len);
    let flip = bytes.len() - 1;
    bytes[flip] ^= 0xFF;
    std::fs::write(&path, &bytes).unwrap();

    let reader = LogReader::open(&path).unwrap();
    assert!(reader.recovered());
    assert_eq!(reader.chunks().len(), n - 1);
    assert_eq!(reader.total_frames(), kept);
    assert_eq!(reader.ignored_bytes(), bytes.len() as u64 - last.offset);
    assert_eq!(reader.frames().count() as u64, kept);
    assert!(reader.frames().all(|f| f.is_ok()));
}

#[test]
fn bad_crc_in_middle_with_valid_footer_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bglog");
    write_finished(&path, 200);
    let full = LogReader::open(&path).unwrap();
    let all_frames: Vec<CanFrame> = full.frames().collect::<Result<_, _>>().unwrap();
    let chunk1 = full.chunks()[1];
    let chunk2 = full.chunks()[2];
    let first_chunk_frames = full.chunks()[0].frame_count as usize;
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[(chunk2.offset - 1) as usize] ^= 0xFF; // last payload byte of chunk 1
    std::fs::write(&path, &bytes).unwrap();

    // open succeeds (the index is valid); iteration fails at chunk 1, never skipping it.
    let reader = LogReader::open(&path).unwrap();
    assert!(!reader.recovered());
    let events: Vec<_> = reader.events().collect();
    let first_err = events.iter().position(Result::is_err).expect("an error");
    match &events[first_err] {
        Err(LogError::Corrupt { offset, .. }) => assert_eq!(*offset, chunk1.offset),
        other => panic!("unexpected {other:?}"),
    }
    assert_eq!(first_err, events.len() - 1, "iteration ends at the error");
    let ok_frames: Vec<CanFrame> = events[..first_err]
        .iter()
        .filter_map(|e| match e {
            Ok(LogEvent::Frame(f)) => Some(*f),
            _ => None,
        })
        .collect();
    assert_eq!(ok_frames, all_frames[..first_chunk_frames]);
}

#[test]
fn non_log_files_are_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.bglog");
    let magic = b"BGLOG\0\r\n";
    for content in [&b""[..], &b"hello world\n"[..], &magic[..5], &magic[..7]] {
        std::fs::write(&path, content).unwrap();
        assert!(
            matches!(LogReader::open(&path), Err(LogError::BadMagic)),
            "{content:?}"
        );
    }
    // Correct magic but truncated header: Corrupt.
    for len in [8, 12, 14, 20] {
        let mut content = magic.to_vec();
        content.extend_from_slice(&1u16.to_le_bytes());
        content.extend_from_slice(&1000u32.to_le_bytes());
        content.truncate(len);
        std::fs::write(&path, &content).unwrap();
        assert!(
            matches!(LogReader::open(&path), Err(LogError::Corrupt { .. })),
            "len {len}"
        );
    }
    // Magic + version 2.
    let mut content = magic.to_vec();
    content.extend_from_slice(&2u16.to_le_bytes());
    content.extend_from_slice(&[0; 32]);
    std::fs::write(&path, &content).unwrap();
    assert!(matches!(
        LogReader::open(&path),
        Err(LogError::UnsupportedVersion(2))
    ));
}

#[test]
fn header_only_file_is_recovered_empty() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bglog");
    drop(LogWriter::create(&path, &header()).unwrap());
    let reader = LogReader::open(&path).unwrap();
    assert!(reader.recovered());
    assert_eq!(reader.chunks().len(), 0);
    assert_eq!(reader.total_frames(), 0);
    assert_eq!(reader.ignored_bytes(), 0);
    assert_eq!(reader.events().count(), 0);
}
