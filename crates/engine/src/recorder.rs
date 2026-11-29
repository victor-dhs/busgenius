//! Recorder: writes the batches of one or more acquisitions to a native log file.

use std::collections::BTreeMap;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use busgenius_logio::{LogError, LogEvent, LogWriter};
use crossbeam_channel::{Receiver, RecvTimeoutError};

use crate::Batch;

/// How long the thread waits for a batch before polling the writer and the stop flag.
const POLL_INTERVAL: Duration = Duration::from_millis(100);

/// What was recorded for one channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChannelRecordSummary {
    /// Frames written to the file.
    pub frames_written: u64,
    /// Frames lost before reaching the recorder, as marked by gap markers in the file.
    pub frames_lost: u64,
}

/// Summary of a finished recording.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RecordSummary {
    /// Per-channel counts, for every channel that delivered at least one batch.
    pub channels: BTreeMap<u8, ChannelRecordSummary>,
    /// Bytes written to the file, header and footer included.
    pub bytes: u64,
    /// Span between the first and the last frame timestamp written, in microseconds
    /// (0 when no frame was written).
    pub duration_us: u64,
}

#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    frames_written: AtomicU64,
}

/// A dedicated thread that writes received batches to a log file and marks lost frames.
///
/// It ends on [`Recorder::stop`] or when every source feeding its receiver has stopped; in
/// both cases it first drains the queue, then closes the file. A write error stops the
/// recording (the acquisitions keep running) and is returned by [`Recorder::stop`];
/// [`Recorder::is_finished`] tells when the thread has ended on its own.
#[must_use = "call stop() to get the summary and any write error"]
pub struct Recorder {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<Result<RecordSummary, LogError>>>,
}

impl Recorder {
    /// Starts recording the batches received on `receiver` with `writer`.
    ///
    /// # Errors
    ///
    /// Returns an error if the operating system cannot create the thread.
    pub fn spawn(writer: LogWriter, receiver: Receiver<Batch>) -> io::Result<Self> {
        let shared = Arc::new(Shared::default());
        let thread_shared = Arc::clone(&shared);
        let thread = thread::Builder::new()
            .name("recorder".into())
            .spawn(move || run(writer, &receiver, &thread_shared))?;
        Ok(Self {
            shared,
            thread: Some(thread),
        })
    }

    /// Frames written so far; readable while the recording runs.
    #[must_use]
    pub fn frames_written(&self) -> u64 {
        self.shared.frames_written.load(Ordering::Relaxed)
    }

    /// Whether the recording thread has ended: every source disconnected, or a write
    /// error. Before [`Recorder::stop`] is called, `true` means the recording ended on
    /// its own and `stop` will return its result immediately.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Drains what is already queued, closes the file and returns the summary. When the
    /// sources are already disconnected, it just waits for the thread to end.
    ///
    /// # Errors
    ///
    /// Returns the first write error met while recording or closing the file.
    pub fn stop(mut self) -> Result<RecordSummary, LogError> {
        self.shared.stop.store(true, Ordering::Release);
        match self.thread.take().map(JoinHandle::join) {
            Some(Ok(result)) => result,
            _ => Err(LogError::Io(io::Error::other("recorder thread panicked"))),
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Running state of the recording thread.
#[derive(Default)]
struct State {
    /// Next `first_frame_index` expected, per channel.
    expected: BTreeMap<u8, u64>,
    /// Timestamp of the last frame written, per channel.
    last_timestamp: BTreeMap<u8, u64>,
    /// Smallest and largest frame timestamp written.
    span: Option<(u64, u64)>,
    channels: BTreeMap<u8, ChannelRecordSummary>,
}

fn write_batch(
    writer: &mut LogWriter,
    state: &mut State,
    shared: &Shared,
    batch: &Batch,
) -> Result<(), LogError> {
    let channel = batch.channel;
    let counts = state.channels.entry(channel).or_default();
    let len = batch.frames.len() as u64;
    if let Some(&expected) = state.expected.get(&channel) {
        if batch.first_frame_index > expected {
            let lost = batch.first_frame_index - expected;
            let timestamp = batch.frames.first().map_or_else(
                || state.last_timestamp.get(&channel).copied().unwrap_or(0),
                |frame| frame.timestamp_us(),
            );
            writer.write_gap(channel, timestamp, lost)?;
            counts.frames_lost += lost;
        }
    }
    state
        .expected
        .insert(channel, batch.first_frame_index + len);
    for frame in batch.frames.iter() {
        writer.write(&LogEvent::Frame(*frame))?;
        counts.frames_written += 1;
        shared.frames_written.fetch_add(1, Ordering::Relaxed);
        let timestamp = frame.timestamp_us();
        state.last_timestamp.insert(channel, timestamp);
        state.span = Some(match state.span {
            Some((min, max)) => (min.min(timestamp), max.max(timestamp)),
            None => (timestamp, timestamp),
        });
    }
    Ok(())
}

fn run(
    mut writer: LogWriter,
    receiver: &Receiver<Batch>,
    shared: &Shared,
) -> Result<RecordSummary, LogError> {
    let mut state = State::default();
    loop {
        match receiver.recv_timeout(POLL_INTERVAL) {
            Ok(batch) => write_batch(&mut writer, &mut state, shared, &batch)?,
            Err(RecvTimeoutError::Timeout) => writer.poll()?,
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if shared.stop.load(Ordering::Acquire) {
            for batch in receiver.try_iter() {
                write_batch(&mut writer, &mut state, shared, &batch)?;
            }
            break;
        }
    }
    let written = writer.finish()?;
    Ok(RecordSummary {
        channels: state.channels,
        bytes: written.bytes,
        duration_us: state.span.map_or(0, |(min, max)| max - min),
    })
}
