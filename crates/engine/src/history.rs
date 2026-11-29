//! Recent history of an acquisition: the last emitted batches, bounded in frames.

use std::collections::VecDeque;

use busgenius_core::CanFrame;

use crate::batch::Batch;

/// Keeps the most recent batches while their total stays within `capacity_frames`.
pub(crate) struct History {
    batches: VecDeque<Batch>,
    frames: usize,
    capacity_frames: usize,
}

impl History {
    pub(crate) fn new(capacity_frames: usize) -> Self {
        Self {
            batches: VecDeque::new(),
            frames: 0,
            capacity_frames,
        }
    }

    /// Appends `batch`, then drops the oldest batches while the total exceeds the capacity.
    pub(crate) fn push(&mut self, batch: &Batch) {
        if batch.frames.is_empty() {
            return;
        }
        self.frames += batch.frames.len();
        self.batches.push_back(batch.clone());
        while self.frames > self.capacity_frames {
            let Some(oldest) = self.batches.pop_front() else {
                break;
            };
            self.frames -= oldest.frames.len();
        }
    }

    /// The newest batches holding at least `max_frames` frames (or all of them), oldest first.
    ///
    /// Only clones the shared frame slices, so the caller can release the lock quickly.
    pub(crate) fn newest_batches(&self, max_frames: usize) -> Vec<Batch> {
        let mut taken = 0;
        let mut newest: Vec<Batch> = Vec::new();
        for batch in self.batches.iter().rev() {
            if taken >= max_frames {
                break;
            }
            taken += batch.frames.len();
            newest.push(batch.clone());
        }
        newest.reverse();
        newest
    }
}

/// Flattens `batches` (oldest first) and keeps the last `max_frames` frames.
pub(crate) fn last_frames(batches: &[Batch], max_frames: usize) -> Vec<CanFrame> {
    let total: usize = batches.iter().map(|batch| batch.frames.len()).sum();
    let skip = total.saturating_sub(max_frames);
    batches
        .iter()
        .flat_map(|batch| batch.frames.iter().copied())
        .skip(skip)
        .collect()
}
