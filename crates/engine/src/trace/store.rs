//! Ring-buffer trace store with a filtered index and a "one row per ID" view.

use std::collections::{BTreeMap, VecDeque};

use busgenius_core::CanFrame;

use super::TraceFilter;

/// Default capacity of the trace store, in frames.
pub const DEFAULT_TRACE_CAPACITY: usize = 1_000_000;

/// Maximum number of rows returned by one window query.
pub const MAX_WINDOW_ROWS: usize = 200;

/// A slice of the filtered trace. `rows[i]` has ordinal `start_ordinal + i`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceWindow {
    /// Generation of the filter the ordinals refer to (bumped by filter changes and clears).
    pub filter_generation: u64,
    /// Ordinal of the oldest filtered frame still in the buffer.
    pub first_ordinal: u64,
    /// Ordinal following the newest filtered frame.
    pub end_ordinal: u64,
    /// Ordinal of the first returned row.
    pub start_ordinal: u64,
    /// Whether the requested start was older than `first_ordinal`.
    pub truncated: bool,
    /// The rows.
    pub rows: Vec<CanFrame>,
}

/// Key of an entry in the fixed view: channel, then identifier; errors last per channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FixedKey {
    /// Data, remote or FD frames sharing channel, id and format.
    Frame {
        /// Channel number.
        channel: u8,
        /// Raw identifier.
        id: u32,
        /// Whether the identifier is extended.
        extended: bool,
    },
    /// Error frames of a channel.
    Error {
        /// Channel number.
        channel: u8,
    },
}

impl Ord for FixedKey {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.sort_tuple().cmp(&other.sort_tuple())
    }
}

impl PartialOrd for FixedKey {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl FixedKey {
    /// Channel, then frames (by id) before errors.
    fn sort_tuple(self) -> (u8, u8, u32, bool) {
        match self {
            Self::Frame {
                channel,
                id,
                extended,
            } => (channel, 0, id, extended),
            Self::Error { channel } => (channel, 1, 0, false),
        }
    }

    fn of(frame: &CanFrame) -> Self {
        if frame.is_error() {
            Self::Error {
                channel: frame.channel(),
            }
        } else {
            Self::Frame {
                channel: frame.channel(),
                id: frame.id().raw(),
                extended: frame.id().is_extended(),
            }
        }
    }
}

/// One row of the fixed view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixedEntry {
    /// Entry key.
    pub key: FixedKey,
    /// Last frame received for this key.
    pub last: CanFrame,
    /// Number of frames received for this key since the last clear.
    pub count: u64,
    /// Timestamp gap between the last two occurrences, if there are at least two.
    pub period_us: Option<u64>,
}

/// Store counters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TraceStats {
    /// Frames received since the last clear.
    pub received: u64,
    /// Frames overwritten in the ring buffer.
    pub evicted: u64,
    /// Frames currently in the buffer that pass the filter.
    pub filtered: u64,
    /// Error frames received since the last clear (including evicted ones).
    pub error_frames: u64,
}

/// Ring buffer of frames with a filtered index of stable absolute ordinals.
#[derive(Debug)]
pub struct TraceStore {
    capacity: usize,
    buffer: VecDeque<CanFrame>,
    /// Sequence number of `buffer[0]`.
    head_seq: u64,
    /// Sequence numbers of the buffered frames passing the filter.
    index: VecDeque<u64>,
    /// Ordinal of `index[0]`.
    first_ordinal: u64,
    filter: TraceFilter,
    filter_generation: u64,
    fixed: BTreeMap<FixedKey, FixedEntry>,
    stats: TraceStats,
}

impl TraceStore {
    /// Creates a store holding up to `capacity` frames (at least 1).
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(1);
        Self {
            capacity,
            buffer: VecDeque::new(),
            head_seq: 0,
            index: VecDeque::new(),
            first_ordinal: 0,
            filter: TraceFilter::default(),
            filter_generation: 0,
            fixed: BTreeMap::new(),
            stats: TraceStats::default(),
        }
    }

    /// Appends frames, evicting the oldest ones when the buffer is full.
    pub fn push(&mut self, frames: &[CanFrame]) {
        for frame in frames {
            self.stats.received += 1;
            if frame.is_error() {
                self.stats.error_frames += 1;
            }
            if self.buffer.len() == self.capacity {
                self.buffer.pop_front();
                if self.index.front() == Some(&self.head_seq) {
                    self.index.pop_front();
                    self.first_ordinal += 1;
                }
                self.head_seq += 1;
                self.stats.evicted += 1;
            }
            let seq = self.head_seq + self.buffer.len() as u64;
            self.buffer.push_back(*frame);
            if self.filter.matches(frame) {
                self.index.push_back(seq);
            }
            self.update_fixed(frame);
        }
    }

    fn update_fixed(&mut self, frame: &CanFrame) {
        let key = FixedKey::of(frame);
        self.fixed
            .entry(key)
            .and_modify(|e| {
                e.period_us = Some(frame.timestamp_us().saturating_sub(e.last.timestamp_us()));
                e.last = *frame;
                e.count += 1;
            })
            .or_insert(FixedEntry {
                key,
                last: *frame,
                count: 1,
                period_us: None,
            });
    }

    /// Replaces the filter, rebuilds the index (ordinals restart at 0) and bumps the generation.
    pub fn set_filter(&mut self, filter: TraceFilter) {
        self.filter = filter;
        self.filter_generation += 1;
        self.first_ordinal = 0;
        let head = self.head_seq;
        self.index = self
            .buffer
            .iter()
            .enumerate()
            .filter(|(_, f)| self.filter.matches(f))
            .map(|(i, _)| head + i as u64)
            .collect();
    }

    /// Returns the current filter.
    #[must_use]
    pub fn filter(&self) -> &TraceFilter {
        &self.filter
    }

    /// Empties buffer, index, fixed view and counters; keeps the filter, bumps the generation.
    pub fn clear(&mut self) {
        self.buffer.clear();
        self.index.clear();
        self.fixed.clear();
        self.head_seq = 0;
        self.first_ordinal = 0;
        self.stats = TraceStats::default();
        self.filter_generation += 1;
    }

    fn end_ordinal(&self) -> u64 {
        self.first_ordinal + self.index.len() as u64
    }

    fn rows(&self, start: u64, count: usize) -> TraceWindow {
        let first = self.first_ordinal;
        let end = self.end_ordinal();
        let count = count.min(MAX_WINDOW_ROWS);
        let start = start.clamp(first, end);
        let available = usize::try_from(end - start).unwrap_or(usize::MAX);
        let rows = (0..count.min(available))
            .map(|i| {
                let pos = usize::try_from(start - first).unwrap_or(usize::MAX) + i;
                let seq = self.index[pos];
                self.buffer[usize::try_from(seq - self.head_seq).unwrap_or(usize::MAX)]
            })
            .collect();
        TraceWindow {
            filter_generation: self.filter_generation,
            first_ordinal: first,
            end_ordinal: end,
            start_ordinal: start,
            truncated: false,
            rows,
        }
    }

    /// The latest `count` filtered rows (capped at [`MAX_WINDOW_ROWS`]).
    #[must_use]
    pub fn tail(&self, count: usize) -> TraceWindow {
        let count = count.min(MAX_WINDOW_ROWS);
        let end = self.end_ordinal();
        let start = end.saturating_sub(count as u64).max(self.first_ordinal);
        self.rows(start, count)
    }

    /// Up to `count` filtered rows from ordinal `from_ordinal`, clamped to the available range.
    #[must_use]
    pub fn window(&self, from_ordinal: u64, count: usize) -> TraceWindow {
        let mut w = self.rows(from_ordinal, count);
        w.truncated = from_ordinal < self.first_ordinal;
        w
    }

    /// One entry per (channel, id) whose last frame passes the filter, sorted.
    #[must_use]
    pub fn fixed_view(&self) -> Vec<FixedEntry> {
        self.fixed
            .values()
            .filter(|e| self.filter.matches(&e.last))
            .cloned()
            .collect()
    }

    /// Current counters.
    #[must_use]
    pub fn stats(&self) -> TraceStats {
        TraceStats {
            filtered: self.index.len() as u64,
            ..self.stats
        }
    }
}
