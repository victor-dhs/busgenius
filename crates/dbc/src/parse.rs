//! Puts the content of the statements together and checks it.

use std::collections::HashSet;

use busgenius_core::CanId;

use crate::lookup::Index;
use crate::syntax::{Mark, Multiplexing, Source, SourceMessage};
use crate::{
    Database, DbcError, IdMatch, Message, Multiplexed, Signal, ValueType, Warning, WarningKind,
    lexer, syntax, text,
};

/// Longest signal that can be decoded, in bits.
const MAX_SIGNAL_BITS: u64 = 64;

impl Database {
    /// Reads the content of a DBC file, whatever the tool that wrote it.
    ///
    /// What cannot be read is skipped; signals that make no sense are kept but marked as not
    /// decodable. Both are listed in [`Database::warnings`].
    ///
    /// # Errors
    ///
    /// [`DbcError::NotDbc`] if nothing in `content` looks like DBC.
    pub fn parse(content: &[u8]) -> Result<Self, DbcError> {
        let text = text::decode(content);
        let statements = lexer::statements(&text);
        if statements.is_empty() {
            return Err(DbcError::NotDbc);
        }
        Ok(build(syntax::read(&statements)))
    }
}

fn build(mut source: Source<'_>) -> Database {
    let mut warnings = std::mem::take(&mut source.warnings);
    let mut seen = HashSet::new();
    let mut messages = Vec::with_capacity(source.messages.len());
    for item in std::mem::take(&mut source.messages) {
        if !seen.insert(item.message.id) {
            warnings.push(Warning {
                line: item.line,
                message: Some(item.message.name.clone()),
                signal: None,
                kind: WarningKind::DuplicateId,
            });
        }
        messages.push(complete(item, &source, &mut warnings));
    }
    warnings.sort_by_key(|w| w.line);
    Database {
        version: source.version,
        nodes: source.nodes,
        index: Index::new(&messages),
        messages,
        warnings,
    }
}

/// Adds to a message what the other statements say about it.
fn complete(item: SourceMessage, source: &Source<'_>, warnings: &mut Vec<Warning>) -> Message {
    let SourceMessage {
        mut message, marks, ..
    } = item;
    message.id_match = id_match(source, message.id);
    message.comment = source.message_comments.get(&message.id).cloned();
    message.cycle_time_ms = attribute(source, message.id, "GenMsgCycleTime")
        .and_then(|ms| ms.parse().ok())
        .filter(|ms| *ms > 0);
    for signal in &mut message.signals {
        describe(signal, message.id, source);
    }

    let conditions = multiplexing(&message, &marks, source);
    for (index, signal) in message.signals.iter_mut().enumerate() {
        let layout = layout_problem(signal, message.length);
        let mux = match &conditions[index] {
            Condition::Always => None,
            Condition::When(m) if ends(&conditions, index) => {
                signal.multiplexed = Some(m.clone());
                None
            }
            _ => Some(WarningKind::InvalidMultiplexing),
        };
        for kind in [layout, mux].into_iter().flatten() {
            signal.decodable = false;
            warnings.push(Warning {
                line: marks[index].line,
                message: Some(message.name.clone()),
                signal: Some(signal.name.clone()),
                kind,
            });
        }
    }
    // A signal named as a multiplexor by SG_MUL_VAL_ is one, even without the M mark.
    let used: Vec<usize> = message
        .signals
        .iter()
        .filter_map(|s| s.multiplexed.as_ref().map(|m| m.multiplexor))
        .collect();
    for index in used {
        message.signals[index].is_multiplexor = true;
    }

    // Last, since the other statements use the names of the declarations.
    for signal in &mut message.signals {
        let long_name = source.long_signal_names.get(&(message.id, &signal.name));
        if let Some(name) = long_name.cloned() {
            signal.name = name;
        }
    }
    if let Some(name) = source.long_message_names.get(&message.id) {
        message.name.clone_from(name);
    }
    message
}

/// Sets the type, comment and labels of a signal.
fn describe(signal: &mut Signal, id: CanId, source: &Source<'_>) {
    let key = (id, signal.name.as_str());
    if let Some(value_type) = source.floats.get(&key) {
        signal.value_type = *value_type;
    }
    signal.comment = source.signal_comments.get(&key).cloned();
    let table = || source.tables.get(source.label_tables.get(&key)?);
    if let Some(labels) = source.labels.get(&key).or_else(table) {
        signal.labels.clone_from(labels);
        for label in &mut signal.labels {
            label.raw = label_value(label.raw, signal.value_type, signal.length);
        }
    }
}

/// Value of a message attribute: the one set on the message, or else the default one.
fn attribute<'a>(source: &Source<'a>, id: CanId, name: &'a str) -> Option<&'a str> {
    source
        .attributes
        .get(&(id, name))
        .or_else(|| source.attribute_defaults.get(name))
        .copied()
}

fn id_match(source: &Source<'_>, id: CanId) -> IdMatch {
    const FORMAT: &str = "VFrameFormat";
    let Some(value) = attribute(source, id, FORMAT) else {
        return IdMatch::Exact;
    };
    // An enumeration is set by index on a message, but by name in its default value.
    let name = value
        .parse()
        .ok()
        .and_then(|index: usize| source.attribute_enums.get(FORMAT)?.get(index).copied())
        .unwrap_or(value);
    if name == "J1939PG" && id.is_extended() {
        IdMatch::J1939Pgn
    } else {
        IdMatch::Exact
    }
}

/// Raw value of a label. Some tools write the labels of unsigned signals as signed numbers:
/// they stand for the same bits.
fn label_value(raw: i128, value_type: ValueType, length: u64) -> i128 {
    if raw < 0 && value_type == ValueType::Unsigned && (1..=MAX_SIGNAL_BITS).contains(&length) {
        let span = 1_i128 << length;
        if raw >= -span / 2 {
            return raw + span;
        }
    }
    raw
}

/// What prevents a signal from being read in a message of `message_length` bytes.
fn layout_problem(signal: &Signal, message_length: u64) -> Option<WarningKind> {
    if !(1..=MAX_SIGNAL_BITS).contains(&signal.length) {
        return Some(WarningKind::UnsupportedLength);
    }
    let float_length = match signal.value_type {
        ValueType::Float32 => Some(32),
        ValueType::Float64 => Some(64),
        _ => None,
    };
    if float_length.is_some_and(|length| length != signal.length) {
        return Some(WarningKind::FloatLength);
    }
    (!signal.fits(message_length)).then_some(WarningKind::OutsideMessage)
}

/// When a signal is present.
enum Condition {
    Always,
    When(Multiplexed),
    /// Multiplexed, but by a signal that does not exist.
    Unknown,
}

/// Condition of each signal of `message`, from `SG_MUL_VAL_` or else from the `m` marks.
#[allow(clippy::single_range_in_vec_init)]
fn multiplexing(message: &Message, marks: &[Mark], source: &Source<'_>) -> Vec<Condition> {
    let signals = &message.signals;
    let position = |name: &str| signals.iter().position(|s| s.name == name);
    let main = signals
        .iter()
        .zip(marks)
        .position(|(s, mark)| s.is_multiplexor && mark.multiplexed == Multiplexing::None);

    signals
        .iter()
        .zip(marks)
        .map(|(signal, &Mark { multiplexed, .. })| {
            // Signals sharing a name have one line each, told apart by the value of the mark.
            let line = source
                .mux_lines
                .get(&(message.id, signal.name.as_str()))
                .and_then(|lines| {
                    lines
                        .iter()
                        .find(|(_, values)| match multiplexed {
                            Multiplexing::Value(m) => values.iter().any(|v| v.contains(&m)),
                            _ => false,
                        })
                        .or_else(|| lines.first())
                });
            let (multiplexor, values) = match (line, multiplexed) {
                (Some((name, values)), _) => (position(name), values.clone()),
                (None, Multiplexing::Value(value)) => (main, vec![value..=value]),
                (None, Multiplexing::None) => return Condition::Always,
                (None, Multiplexing::Unknown) => return Condition::Unknown,
            };
            multiplexor.map_or(Condition::Unknown, |multiplexor| {
                Condition::When(Multiplexed {
                    multiplexor,
                    values,
                })
            })
        })
        .collect()
}

/// Whether following the multiplexors from signal `index` ends at a signal always present.
fn ends(conditions: &[Condition], index: usize) -> bool {
    let mut current = index;
    for _ in 0..conditions.len() {
        match &conditions[current] {
            Condition::Always => return true,
            Condition::When(m) => current = m.multiplexor,
            Condition::Unknown => return false,
        }
    }
    false
}
