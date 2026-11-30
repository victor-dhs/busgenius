//! Acquisition engine: batched reader threads with fan-out and recent history, plus a
//! demo frame generator.

mod acquisition;
mod batch;
mod generator;
mod history;
mod recorder;
mod tap;

pub use acquisition::{Acquisition, AcquisitionConfig, AcquisitionStats, TimeOffset};
pub use batch::Batch;
pub use crossbeam_channel::Receiver;
pub use generator::{Generator, GeneratorSummary};
pub use recorder::{ChannelRecordSummary, RecordSummary, Recorder};
pub use tap::{Losses, Tap};
