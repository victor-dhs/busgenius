//! Writer of native log files (spec §5.4).

use std::fmt::Debug;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use crate::chunk::{CHUNK_HEADER_LEN, ChunkHeader, ChunkInfo, Footer, encode_index, index_crc};
use crate::{LogError, LogEvent, LogHeader, encode_event};

/// Minimum delay between two `sync_data` calls.
const SYNC_INTERVAL: Duration = Duration::from_secs(1);

/// Destination of the bytes: a file, or a probe in tests.
trait Sink: Write + Debug + Send {
    fn sync(&mut self) -> std::io::Result<()>;
}

impl Sink for File {
    fn sync(&mut self) -> std::io::Result<()> {
        self.sync_data()
    }
}

fn poisoned() -> LogError {
    LogError::Io(std::io::Error::other(
        "log writer is unusable after an earlier I/O error",
    ))
}

/// When a chunk is closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkLimits {
    /// A chunk closes as soon as its payload reaches this many bytes.
    pub max_payload_bytes: usize,
    /// A non-empty chunk closes once it is older than this (checked by `write` and `poll`).
    pub max_age: Duration,
}

impl Default for ChunkLimits {
    fn default() -> Self {
        Self {
            max_payload_bytes: 64 * 1024,
            max_age: Duration::from_secs(1),
        }
    }
}

/// What a finished recording contains.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteSummary {
    /// Frames written.
    pub frames: u64,
    /// Frames lost, as the sum of the gap markers written.
    pub lost: u64,
    /// Chunks written.
    pub chunks: u32,
    /// Size of the finished file, in bytes.
    pub bytes: u64,
}

/// Writes a native log file.
///
/// Dropping the writer without calling [`LogWriter::finish`] writes nothing more: the file
/// is left as after a crash (closed chunks only, no index, no footer). The same holds after
/// an I/O error: the writer then refuses everything, so a partial block is never followed
/// by an index with wrong offsets.
#[derive(Debug)]
pub struct LogWriter {
    file: Box<dyn Sink>,
    /// Set after any I/O error: the file may hold a partial block.
    failed: bool,
    /// A closed chunk has been written but not yet synced.
    unsynced: bool,
    limits: ChunkLimits,
    /// Current end of the file.
    offset: u64,
    payload: Vec<u8>,
    record_count: u32,
    frame_count: u32,
    ts_min: u64,
    ts_max: u64,
    chunk_started: Option<Instant>,
    last_sync: Instant,
    index: Vec<ChunkInfo>,
    frames: u64,
    lost: u64,
}

impl LogWriter {
    /// Creates `path` (which must not exist) and writes the file header.
    pub fn create(path: &Path, header: &LogHeader) -> Result<Self, LogError> {
        Self::create_with_limits(path, header, ChunkLimits::default())
    }

    /// Like [`LogWriter::create`] with explicit chunk limits.
    pub fn create_with_limits(
        path: &Path,
        header: &LogHeader,
        limits: ChunkLimits,
    ) -> Result<Self, LogError> {
        let bytes = header.encode()?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::AlreadyExists {
                    LogError::AlreadyExists(path.to_path_buf())
                } else {
                    LogError::Io(e)
                }
            })?;
        file.write_all(&bytes)?;
        file.flush()?;
        Ok(Self::from_sink(Box::new(file), bytes.len() as u64, limits))
    }

    fn from_sink(file: Box<dyn Sink>, offset: u64, limits: ChunkLimits) -> Self {
        Self {
            file,
            failed: false,
            unsynced: false,
            limits,
            offset,
            payload: Vec::new(),
            record_count: 0,
            frame_count: 0,
            ts_min: u64::MAX,
            ts_max: 0,
            chunk_started: None,
            last_sync: Instant::now(),
            index: Vec::new(),
            frames: 0,
            lost: 0,
        }
    }

    /// Appends one event to the current chunk, closing the chunk if it is full or old.
    ///
    /// Timestamps of gap markers count for the chunk bounds like those of frames.
    pub fn write(&mut self, event: &LogEvent) -> Result<(), LogError> {
        if self.failed {
            return Err(poisoned());
        }
        let timestamp_us = match event {
            LogEvent::Frame(frame) => {
                self.frame_count += 1;
                self.frames += 1;
                frame.timestamp_us()
            }
            LogEvent::Gap {
                timestamp_us, lost, ..
            } => {
                self.lost += u64::from(*lost);
                *timestamp_us
            }
        };
        encode_event(event, &mut self.payload);
        self.record_count += 1;
        self.ts_min = self.ts_min.min(timestamp_us);
        self.ts_max = self.ts_max.max(timestamp_us);
        let started = *self.chunk_started.get_or_insert_with(Instant::now);
        if self.payload.len() >= self.limits.max_payload_bytes
            || started.elapsed() >= self.limits.max_age
        {
            self.close_chunk()?;
        }
        Ok(())
    }

    /// Records that `lost` frames of `channel` were missed at `timestamp_us`.
    ///
    /// A count above `u32::MAX` is split into several markers; zero writes nothing.
    pub fn write_gap(&mut self, channel: u8, timestamp_us: u64, lost: u64) -> Result<(), LogError> {
        let mut remaining = lost;
        while remaining > 0 {
            let part = u32::try_from(remaining).unwrap_or(u32::MAX);
            self.write(&LogEvent::Gap {
                channel,
                timestamp_us,
                lost: part,
            })?;
            remaining -= u64::from(part);
        }
        Ok(())
    }

    /// Closes the current chunk if it is not empty and older than `max_age`, and syncs a
    /// closed chunk whose sync was postponed.
    ///
    /// Call it regularly so that low traffic does not sit in memory or in the OS cache.
    pub fn poll(&mut self) -> Result<(), LogError> {
        if self.failed {
            return Err(poisoned());
        }
        if let Some(started) = self.chunk_started
            && started.elapsed() >= self.limits.max_age
        {
            self.close_chunk()?;
        }
        self.sync_if_due()
    }

    /// Closes the current chunk, writes the index and the footer and syncs the file.
    ///
    /// After an earlier I/O error nothing is written and an error is returned, leaving a
    /// file shaped like a crash (recoverable by scanning).
    pub fn finish(mut self) -> Result<WriteSummary, LogError> {
        if self.failed {
            return Err(poisoned());
        }
        self.close_chunk()?;
        let index_bytes = encode_index(&self.index);
        let footer = Footer {
            index_offset: self.offset,
            total_frames: self.frames,
            total_lost: self.lost,
            index_crc: index_crc(&index_bytes),
        };
        let mut tail = index_bytes;
        tail.extend_from_slice(&footer.encode());
        self.write_out(&tail)?;
        self.sync_now()?;
        self.offset += tail.len() as u64;
        Ok(WriteSummary {
            frames: self.frames,
            lost: self.lost,
            chunks: u32::try_from(self.index.len()).expect("fewer than 2^32 chunks"),
            bytes: self.offset,
        })
    }

    /// `write_all` + `flush`; any failure poisons the writer.
    fn write_out(&mut self, bytes: &[u8]) -> Result<(), LogError> {
        if let Err(e) = self.file.write_all(bytes).and_then(|()| self.file.flush()) {
            self.failed = true;
            return Err(e.into());
        }
        Ok(())
    }

    /// Syncs a closed but unsynced chunk once the last sync is old enough.
    fn sync_if_due(&mut self) -> Result<(), LogError> {
        if self.unsynced && self.last_sync.elapsed() >= SYNC_INTERVAL {
            self.sync_now()?;
        }
        Ok(())
    }

    fn sync_now(&mut self) -> Result<(), LogError> {
        if let Err(e) = self.file.sync() {
            self.failed = true;
            return Err(e.into());
        }
        self.unsynced = false;
        self.last_sync = Instant::now();
        Ok(())
    }

    /// Writes the current chunk (if any) in one `write_all`, then flushes.
    fn close_chunk(&mut self) -> Result<(), LogError> {
        if self.record_count == 0 {
            return Ok(());
        }
        let header = ChunkHeader {
            seq: u32::try_from(self.index.len()).expect("fewer than 2^32 chunks"),
            record_count: self.record_count,
            frame_count: self.frame_count,
            payload_len: u32::try_from(self.payload.len()).expect("chunk payload fits in u32"),
            ts_min: self.ts_min,
            ts_max: self.ts_max,
            crc: 0,
        };
        let mut block = Vec::with_capacity(CHUNK_HEADER_LEN + self.payload.len());
        block.extend_from_slice(&header.encode(&self.payload));
        block.extend_from_slice(&self.payload);
        self.write_out(&block)?;
        self.unsynced = true;
        self.index.push(ChunkInfo {
            offset: self.offset,
            ts_min: self.ts_min,
            ts_max: self.ts_max,
            frame_count: self.frame_count,
        });
        self.offset += block.len() as u64;
        self.payload.clear();
        self.record_count = 0;
        self.frame_count = 0;
        self.ts_min = u64::MAX;
        self.ts_max = 0;
        self.chunk_started = None;
        self.sync_if_due()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[derive(Debug, Default)]
    struct Probe {
        written: usize,
        syncs: usize,
        /// Accept at most this many bytes in total, then fail.
        fail_after: Option<usize>,
    }

    #[derive(Debug, Clone)]
    struct ProbeSink(Arc<Mutex<Probe>>);

    impl Write for ProbeSink {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            let mut p = self.0.lock().unwrap();
            if let Some(limit) = p.fail_after {
                if p.written >= limit {
                    return Err(std::io::Error::other("disk full"));
                }
                let n = buf.len().min(limit - p.written);
                p.written += n;
                return Ok(n);
            }
            p.written += buf.len();
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl Sink for ProbeSink {
        fn sync(&mut self) -> std::io::Result<()> {
            self.0.lock().unwrap().syncs += 1;
            Ok(())
        }
    }

    fn event(ts: u64) -> LogEvent {
        LogEvent::Gap {
            channel: 0,
            timestamp_us: ts,
            lost: 1,
        }
    }

    fn probe_writer() -> (LogWriter, Arc<Mutex<Probe>>) {
        let probe = Arc::new(Mutex::new(Probe::default()));
        let writer = LogWriter::from_sink(
            Box::new(ProbeSink(probe.clone())),
            0,
            ChunkLimits::default(),
        );
        (writer, probe)
    }

    #[test]
    fn poll_syncs_a_chunk_closed_while_the_sync_was_throttled() {
        let (mut writer, probe) = probe_writer();
        writer.write(&event(1)).unwrap();
        writer.close_chunk().unwrap(); // last sync is recent: throttled
        assert_eq!(probe.lock().unwrap().syncs, 0);
        writer.poll().unwrap();
        assert_eq!(probe.lock().unwrap().syncs, 0);
        writer.last_sync -= Duration::from_secs(2);
        writer.poll().unwrap();
        assert_eq!(probe.lock().unwrap().syncs, 1);
        writer.last_sync -= Duration::from_secs(2);
        writer.poll().unwrap();
        assert_eq!(probe.lock().unwrap().syncs, 1, "nothing left to sync");
    }

    #[test]
    fn writer_refuses_everything_after_an_io_error() {
        let (mut writer, probe) = probe_writer();
        probe.lock().unwrap().fail_after = Some(10);
        writer.write(&event(1)).unwrap();
        assert!(writer.close_chunk().is_err());
        probe.lock().unwrap().fail_after = None; // the disk "recovers"
        assert!(writer.write(&event(2)).is_err());
        assert!(writer.poll().is_err());
        let written = probe.lock().unwrap().written;
        assert!(writer.finish().is_err());
        assert_eq!(probe.lock().unwrap().written, written, "no index or footer");
    }
}
