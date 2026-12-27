//! Finding messages and signals by what the files say about them.

use std::path::Path;

use crate::{DatabaseSet, Message, Signal};

/// A message found by [`DatabaseSet::search`].
#[derive(Debug, Clone, PartialEq)]
pub struct Found<'a> {
    /// File of the message.
    pub path: &'a Path,
    /// Position in [`Database::messages`](crate::Database::messages).
    pub index: usize,
    /// The message.
    pub message: &'a Message,
    /// The signals that made it match; empty when its own texts were enough.
    pub signals: Vec<&'a Signal>,
}

impl DatabaseSet {
    /// The messages for which every word of `query` is in the name, the comment or the
    /// hexadecimal identifier, or in the name or the comment of a signal. An empty query gives
    /// every message.
    #[must_use]
    pub fn search(&self, query: &str) -> Vec<Found<'_>> {
        let query = query.to_lowercase();
        let words: Vec<&str> = query
            .split_whitespace()
            .map(|word| word.strip_prefix("0x").unwrap_or(word))
            .collect();
        let mut found = Vec::new();
        for file in self.files() {
            let Ok(database) = &file.content else {
                continue;
            };
            for (index, message) in database.messages.iter().enumerate() {
                if let Some(signals) = matching_signals(message, &words) {
                    found.push(Found {
                        path: &file.path,
                        index,
                        message,
                        signals,
                    });
                }
            }
        }
        found
    }
}

/// `None` when a word is nowhere in the message. Otherwise, the signals that hold the words
/// the message itself does not.
fn matching_signals<'a>(message: &'a Message, words: &[&str]) -> Option<Vec<&'a Signal>> {
    let width = if message.id.is_extended() { 8 } else { 3 };
    let own = searched(&message.name, message.comment.as_deref());
    let id = format!("{:0width$x}", message.id.raw());
    let missing: Vec<_> = words
        .iter()
        .filter(|word| !own.contains(**word) && !id.contains(**word))
        .collect();
    if missing.is_empty() {
        return Some(Vec::new());
    }
    let mut seen = vec![false; missing.len()];
    let mut signals = Vec::new();
    for signal in &message.signals {
        let text = searched(&signal.name, signal.comment.as_deref());
        let mut matches = false;
        for (word, seen) in missing.iter().zip(&mut seen) {
            if text.contains(**word) {
                *seen = true;
                matches = true;
            }
        }
        if matches {
            signals.push(signal);
        }
    }
    seen.iter().all(|seen| *seen).then_some(signals)
}

fn searched(name: &str, comment: Option<&str>) -> String {
    format!("{name}\n{}", comment.unwrap_or_default()).to_lowercase()
}
