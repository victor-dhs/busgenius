//! Which message a frame carries.

use std::collections::HashMap;

use busgenius_core::{CanFrame, CanId};

use crate::{Database, IdMatch, Message};

/// Positions in [`Database::messages`]. When messages share an identifier, the first one wins.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Index {
    by_id: HashMap<CanId, usize>,
    by_pgn: HashMap<u32, usize>,
}

impl Index {
    pub fn new(messages: &[Message]) -> Self {
        let mut index = Self::default();
        for (position, message) in messages.iter().enumerate() {
            index.by_id.entry(message.id).or_insert(position);
            if message.id_match == IdMatch::J1939Pgn {
                index.by_pgn.entry(pgn(message.id)).or_insert(position);
            }
        }
        index
    }
}

impl Database {
    /// The message that `frame` carries, if the database declares it.
    ///
    /// The exact identifier comes first, so that a message declared for one source address is
    /// preferred to another one with the same PGN.
    #[must_use]
    pub fn message_for(&self, frame: &CanFrame) -> Option<&Message> {
        if frame.is_error() {
            return None;
        }
        self.message_by_id(frame.id())
    }

    pub(crate) fn message_by_id(&self, id: CanId) -> Option<&Message> {
        let position = self.index.by_id.get(&id).or_else(|| {
            id.is_extended()
                .then(|| self.index.by_pgn.get(&pgn(id)))
                .flatten()
        })?;
        self.messages.get(*position)
    }
}

/// J1939 parameter group of an extended identifier: without the priority and the source
/// address, nor the destination address that takes the low byte when the format is below 240.
fn pgn(id: CanId) -> u32 {
    let pgn = (id.raw() >> 8) & 0x3_FFFF;
    let format = (pgn >> 8) & 0xFF;
    if format < 240 { pgn & 0x3_FF00 } else { pgn }
}
