//! Acquisition engine: batched reader threads with fan-out and recent history, plus a
//! demo frame generator.

mod acquisition;
mod batch;
mod generator;
mod history;
mod recorder;
mod session;
mod tap;
mod trace;

pub use acquisition::{Acquisition, AcquisitionConfig, AcquisitionStats, TimeOffset};
pub use batch::Batch;
pub use crossbeam_channel::Receiver;
pub use generator::{Generator, GeneratorSummary};
pub use recorder::{ChannelRecordSummary, RecordSummary, Recorder};
pub use session::{LiveSession, SessionError, SourceConfig, SourceStatus, VIRTUAL_INTERFACE};
pub use tap::{Losses, Tap};
pub use trace::{
    DEFAULT_TRACE_CAPACITY, DirectionFilter, FilterError, FixedEntry, FixedKey, FrameKinds,
    IdFormat, MAX_WINDOW_ROWS, TraceFilter, TraceRow, TraceStats, TraceStore, TraceWindow, id_text,
    parse_id_list, parse_mask, trace_row,
};
