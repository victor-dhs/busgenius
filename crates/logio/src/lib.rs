//! Native log format, with ASC/BLF/TRC import and ASC/CSV export planned.
//!
//! The native `.bglog` format is implemented ([`LogWriter`], [`LogReader`], records in
//! [`encode_event`]/[`decode_event`]; see `docs/adr/0001-format-natif.md`). ASC/BLF/TRC import
//! and ASC/CSV export are planned for milestone M7 (`PERIMETRE_MVP.md`).

mod chunk;
mod error;
mod event;
mod header;
mod reader;
mod record;
mod writer;

pub use chunk::ChunkInfo;
pub use error::LogError;
pub use event::LogEvent;
pub use header::{ChannelInfo, LogHeader};
pub use reader::LogReader;
pub use record::{FLAG_DIRECTION_TX, FLAG_GAP, RECORD_HEADER_LEN, decode_event, encode_event};
pub use writer::{ChunkLimits, LogWriter, WriteSummary};
