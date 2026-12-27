//! DBC databases: reading them, and decoding frames with them.
//!
//! [`Database::parse`] never gives up on a file because of one line: what cannot be read is
//! skipped and listed in [`Database::warnings`]. It works in four steps, one module each:
//!
//! 1. `text`: bytes to text, whatever the encoding and the line ends;
//! 2. `lexer`: text to statements (`BO_ …`, `SG_ …`, `CM_ …;`), each a list of tokens;
//! 3. `syntax`: each statement on its own, to the messages and what is said about them;
//! 4. `parse`: puts everything together and checks that the signals make sense.
//!
//! [`Database::message_for`] then finds the message of a frame, and [`Message::decode`] the
//! values of its signals. [`DatabaseSet`] keeps several files together.

mod decode;
mod error;
mod lexer;
mod lookup;
mod model;
mod parse;
mod search;
mod set;
mod syntax;
mod text;

pub use decode::{DecodedSignal, RawValue, Value};
pub use error::{DbcError, Warning, WarningKind};
pub use model::{
    ByteOrder, Database, IdMatch, Message, Multiplexed, Signal, ValueLabel, ValueType,
};
pub use search::Found;
pub use set::{Conflict, DatabaseFile, DatabaseSet, LoadError};
