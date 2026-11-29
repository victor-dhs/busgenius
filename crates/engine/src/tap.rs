//! Subscriber endpoints: a bounded batch queue plus per-channel lost-frame counters.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crossbeam_channel::{Receiver, SendTimeoutError, Sender, TrySendError, bounded};

use crate::batch::Batch;

/// Outcome of offering a batch to a subscriber.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Delivery {
    /// The subscriber still listens (the batch was queued or counted lost).
    Alive,
    /// The receiver was dropped: the subscriber must be removed.
    Disconnected,
}

/// Sending side of a subscription to one or more acquisitions.
///
/// Created with its [`Receiver`] by [`Tap::bounded`] and passed to
/// [`Acquisition::subscribe`](crate::Acquisition::subscribe). A full queue never blocks
/// the acquisition: the batch is skipped for this subscriber and its frames are counted
/// in [`Tap::losses`].
#[derive(Debug, Clone)]
pub struct Tap {
    sender: Sender<Batch>,
    losses: Losses,
}

impl Tap {
    /// Creates a subscription whose queue holds at most `capacity_batches` batches.
    #[must_use]
    pub fn bounded(capacity_batches: usize) -> (Self, Receiver<Batch>) {
        let (sender, receiver) = bounded(capacity_batches);
        let tap = Self {
            sender,
            losses: Losses::default(),
        };
        (tap, receiver)
    }

    /// Lost-frame counters of this subscription, shared by every clone of the tap.
    #[must_use]
    pub fn losses(&self) -> Losses {
        self.losses.clone()
    }

    /// Queues `batch` without blocking; a full queue counts its frames as lost.
    pub(crate) fn offer(&self, batch: &Batch) -> Delivery {
        match self.sender.try_send(batch.clone()) {
            Ok(()) => Delivery::Alive,
            Err(TrySendError::Full(batch)) => {
                self.losses.add(&batch);
                Delivery::Alive
            }
            Err(TrySendError::Disconnected(_)) => Delivery::Disconnected,
        }
    }

    /// Queues `batch`, waiting at most `timeout`; on timeout its frames are counted as lost.
    pub(crate) fn offer_blocking(&self, batch: &Batch, timeout: Duration) {
        match self.sender.send_timeout(batch.clone(), timeout) {
            Ok(()) | Err(SendTimeoutError::Disconnected(_)) => {}
            Err(SendTimeoutError::Timeout(batch)) => self.losses.add(&batch),
        }
    }
}

/// Lost-frame counters of a [`Tap`], one per channel.
///
/// Holds no sender, so keeping it does not keep the subscription's receiver connected.
#[derive(Debug, Clone)]
pub struct Losses {
    counts: Arc<[AtomicU64; 256]>,
}

impl Default for Losses {
    fn default() -> Self {
        Self {
            counts: Arc::new(std::array::from_fn(|_| AtomicU64::new(0))),
        }
    }
}

impl Losses {
    /// Frames of `channel` dropped because the subscriber's queue was full.
    #[must_use]
    pub fn lost(&self, channel: u8) -> u64 {
        self.counts[usize::from(channel)].load(Ordering::Relaxed)
    }

    /// Frames dropped on every channel.
    #[must_use]
    pub fn total(&self) -> u64 {
        self.counts
            .iter()
            .map(|count| count.load(Ordering::Relaxed))
            .fold(0, u64::saturating_add)
    }

    fn add(&self, batch: &Batch) {
        let frames = u64::try_from(batch.frames.len()).unwrap_or(u64::MAX);
        self.counts[usize::from(batch.channel)].fetch_add(frames, Ordering::Relaxed);
    }
}
