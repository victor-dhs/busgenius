//! Content of a DBC file, as the rest of the application sees it.

use std::ops::RangeInclusive;

use busgenius_core::CanId;

use crate::Warning;
use crate::lookup::Index;

/// The messages declared by one DBC file.
#[derive(Debug, Clone, PartialEq)]
pub struct Database {
    /// Version text of the file, often empty.
    pub version: String,
    /// Names of the network nodes.
    pub nodes: Vec<String>,
    /// Messages, in file order.
    pub messages: Vec<Message>,
    /// Problems that did not prevent reading the file.
    pub warnings: Vec<Warning>,
    pub(crate) index: Index,
}

/// A message (`BO_`).
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    /// Identifier declared in the file.
    pub id: CanId,
    /// How the identifier of a frame is compared with `id`.
    pub id_match: IdMatch,
    /// Name.
    pub name: String,
    /// Payload length in bytes.
    pub length: u64,
    /// Node that sends the message, if declared.
    pub transmitter: Option<String>,
    /// Comment, if any.
    pub comment: Option<String>,
    /// Period in milliseconds (`GenMsgCycleTime`), if declared and not 0.
    pub cycle_time_ms: Option<u32>,
    /// Signals, in file order. Names are not always unique: a file can declare the same name
    /// under several multiplexor values.
    pub signals: Vec<Signal>,
}

/// How a frame identifier is matched to a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdMatch {
    /// Same identifier and format.
    Exact,
    /// J1939 (`VFrameFormat` is `J1939PG`): same PGN, whatever the priority and source address.
    J1939Pgn,
}

/// A signal (`SG_`).
#[derive(Debug, Clone, PartialEq)]
pub struct Signal {
    /// Name.
    pub name: String,
    /// Start bit as written in the file: the least significant bit in Intel order, the most
    /// significant one in Motorola order.
    pub start_bit: u64,
    /// Length in bits.
    pub length: u64,
    /// Byte order.
    pub byte_order: ByteOrder,
    /// Type of the raw value.
    pub value_type: ValueType,
    /// Physical value = raw value × `factor` + `offset`.
    pub factor: f64,
    /// See `factor`.
    pub offset: f64,
    /// Physical range `(minimum, maximum)`; `None` for `[0|0]`, which means "not specified".
    pub range: Option<(f64, f64)>,
    /// Unit, often empty.
    pub unit: String,
    /// Nodes that read the signal.
    pub receivers: Vec<String>,
    /// Comment, if any.
    pub comment: Option<String>,
    /// Texts of some raw values (`VAL_`), in file order.
    pub labels: Vec<ValueLabel>,
    /// Whether the value of this signal selects which other signals are present.
    pub is_multiplexor: bool,
    /// When the signal is present only for some values of a multiplexor.
    pub multiplexed: Option<Multiplexed>,
    /// `false` when the declaration is unusable; a [`Warning`] then says why.
    pub decodable: bool,
}

/// Order of the bytes of a signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByteOrder {
    /// Little endian.
    Intel,
    /// Big endian.
    Motorola,
}

/// Type of the raw value of a signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueType {
    /// Unsigned integer.
    Unsigned,
    /// Two's complement integer.
    Signed,
    /// IEEE 754, 32 bits.
    Float32,
    /// IEEE 754, 64 bits.
    Float64,
}

/// Text of a raw value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueLabel {
    /// Raw value, within what the signal can hold: `-1` written in the file for an unsigned
    /// 8-bit signal is `255` here.
    pub raw: i128,
    /// Text.
    pub text: String,
}

/// When a multiplexed signal is present.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Multiplexed {
    /// Index of the multiplexor in [`Message::signals`]. It can be multiplexed itself.
    pub multiplexor: usize,
    /// Raw values of the multiplexor for which the signal is present.
    pub values: Vec<RangeInclusive<u64>>,
}
