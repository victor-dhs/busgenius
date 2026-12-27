//! Errors and warnings raised while reading a DBC file.

use std::fmt;

/// Why a file could not be read at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DbcError {
    /// Nothing in the file looks like DBC.
    #[error("not a DBC file")]
    NotDbc,
}

/// A problem in a file that could still be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    /// Line of the statement, from 1.
    pub line: usize,
    /// Name of the message, when known.
    pub message: Option<String>,
    /// Name of the signal, when the problem is about one signal.
    pub signal: Option<String>,
    /// What is wrong.
    pub kind: WarningKind,
}

/// What is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningKind {
    /// The statement could not be read, entirely or in part; the rest of it is ignored.
    Unreadable,
    /// The identifier of the message does not fit in 29 bits: the message is ignored.
    InvalidId,
    /// Another message above in the file has the same identifier.
    DuplicateId,
    /// The signal is empty or longer than 64 bits.
    UnsupportedLength,
    /// The signal is declared as a float but is not 32 (float) or 64 (double) bits long.
    FloatLength,
    /// Some bits of the signal are outside the message.
    OutsideMessage,
    /// The multiplexor of the signal is missing, or depends on the signal itself.
    InvalidMultiplexing,
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: ", self.line)?;
        match (&self.message, &self.signal) {
            (Some(message), Some(signal)) => write!(f, "{message}.{signal}: ")?,
            (Some(name), None) | (None, Some(name)) => write!(f, "{name}: ")?,
            (None, None) => {}
        }
        f.write_str(match self.kind {
            WarningKind::Unreadable => "not readable, ignored",
            WarningKind::InvalidId => "id over 29 bits, message ignored",
            WarningKind::DuplicateId => "another message has the same id",
            WarningKind::UnsupportedLength => "length is not between 1 and 64 bits",
            WarningKind::FloatLength => "length does not match the float type",
            WarningKind::OutsideMessage => "some bits are outside the message",
            WarningKind::InvalidMultiplexing => "multiplexor missing or circular",
        })
    }
}
