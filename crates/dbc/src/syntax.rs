//! From statements to messages, signals and what the file says about them.

use std::collections::HashMap;
use std::ops::RangeInclusive;

use busgenius_core::CanId;

use crate::lexer::{Statement, Token};
use crate::{ByteOrder, IdMatch, Message, Signal, ValueLabel, ValueType, Warning, WarningKind};

const EXTENDED_FLAG: u32 = 1 << 31;
/// Pseudo message that holds the signals belonging to no message.
const INDEPENDENT_SIGNALS: &str = "VECTOR__INDEPENDENT_SIG_MSG";
const NO_NODE: &str = "Vector__XXX";

/// A signal is referred to by its message and its name.
pub type SignalKey<'a> = (CanId, &'a str);

/// One `SG_MUL_VAL_` line: name of the multiplexor and accepted values.
pub type MuxLine<'a> = (&'a str, Vec<RangeInclusive<u64>>);

/// Everything read from the statements, before it is put together.
#[derive(Default)]
pub struct Source<'a> {
    pub version: String,
    pub nodes: Vec<String>,
    pub messages: Vec<SourceMessage>,
    pub message_comments: HashMap<CanId, String>,
    pub signal_comments: HashMap<SignalKey<'a>, String>,
    pub labels: HashMap<SignalKey<'a>, Vec<ValueLabel>>,
    /// Signals whose labels are those of a `VAL_TABLE_`, with its name.
    pub label_tables: HashMap<SignalKey<'a>, &'a str>,
    pub tables: HashMap<&'a str, Vec<ValueLabel>>,
    pub floats: HashMap<SignalKey<'a>, ValueType>,
    pub mux_lines: HashMap<SignalKey<'a>, Vec<MuxLine<'a>>>,
    /// Full names of messages and signals. Vector tools write at most 32 characters where
    /// they are declared, and the full name in an attribute.
    pub long_message_names: HashMap<CanId, String>,
    pub long_signal_names: HashMap<SignalKey<'a>, String>,
    pub attributes: HashMap<(CanId, &'a str), &'a str>,
    pub attribute_defaults: HashMap<&'a str, &'a str>,
    /// Values of the message attributes that are enumerations.
    pub attribute_enums: HashMap<&'a str, Vec<&'a str>>,
    pub warnings: Vec<Warning>,
}

/// A message with what only matters while reading.
pub struct SourceMessage {
    pub line: usize,
    /// Without what comes from other statements.
    pub message: Message,
    /// Same order as the signals of the message.
    pub marks: Vec<Mark>,
}

pub struct Mark {
    pub line: usize,
    pub multiplexed: Multiplexing,
}

/// What the mark of a signal says about its presence.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Multiplexing {
    /// No mark, or `M` alone: the signal is always there.
    None,
    /// `m0`: there for that value of the multiplexor.
    Value(u64),
    /// A mark that means nothing, such as `m` without a number.
    Unknown,
}

/// The statement cannot be read (further).
struct Unreadable;

type Parsed<T> = Result<T, Unreadable>;

/// Reads the statements one by one. One that cannot be read gives a warning and is skipped.
pub fn read<'a>(statements: &[Statement<'a>]) -> Source<'a> {
    let mut source = Source::default();
    let mut current = Current::None;
    for statement in statements {
        let mut tokens = Tokens(&statement.tokens);
        let result = match statement.keyword {
            "BO_" => {
                current = source.message(&mut tokens, statement.line);
                Ok(())
            }
            "SG_" => match current {
                Current::Message => {
                    source.signal(&mut tokens, statement.line);
                    Ok(())
                }
                Current::Skipped => Ok(()),
                Current::None => Err(Unreadable),
            },
            "VERSION" => tokens.text().map(|text| source.version = unescape(text)),
            "BU_" => {
                source.nodes.extend(tokens.nodes());
                Ok(())
            }
            "CM_" => source.comment(&mut tokens),
            "VAL_" => source.value_labels(&mut tokens),
            "VAL_TABLE_" => source.value_table(&mut tokens),
            "BA_" => source.attribute(&mut tokens),
            "BA_DEF_" => source.attribute_definition(&mut tokens),
            "BA_DEF_DEF_" => source.attribute_default(&mut tokens),
            "SIG_VALTYPE_" => source.float_type(&mut tokens),
            "SG_MUL_VAL_" => source.extended_multiplexing(&mut tokens),
            _ => Ok(()),
        };
        if result.is_err() {
            source.warn(statement.line, None, None, WarningKind::Unreadable);
        }
    }
    source
}

/// What a signal is attached to.
enum Current {
    None,
    Message,
    /// A message that is not kept: its signals are not either.
    Skipped,
}

impl<'a> Source<'a> {
    fn warn(
        &mut self,
        line: usize,
        message: Option<&str>,
        signal: Option<&str>,
        kind: WarningKind,
    ) {
        self.warnings.push(Warning {
            line,
            message: message.map(str::to_owned),
            signal: signal.map(str::to_owned),
            kind,
        });
    }

    /// `BO_ 256 Name: 8 Node`
    fn message(&mut self, tokens: &mut Tokens<'_, 'a>, line: usize) -> Current {
        let (Ok(raw), Ok(name)) = (tokens.integer::<u32>(), tokens.word()) else {
            self.warn(line, None, None, WarningKind::Unreadable);
            return Current::Skipped;
        };
        if name == INDEPENDENT_SIGNALS {
            return Current::Skipped;
        }
        let Some(id) = can_id(raw) else {
            self.warn(line, Some(name), None, WarningKind::InvalidId);
            return Current::Skipped;
        };
        tokens.skip(':');
        let Ok(length) = tokens.integer() else {
            self.warn(line, Some(name), None, WarningKind::Unreadable);
            return Current::Skipped;
        };
        self.messages.push(SourceMessage {
            line,
            message: Message {
                id,
                id_match: IdMatch::Exact,
                name: name.to_owned(),
                length,
                transmitter: tokens.nodes().next(),
                comment: None,
                cycle_time_ms: None,
                signals: Vec::new(),
            },
            marks: Vec::new(),
        });
        Current::Message
    }

    fn signal(&mut self, tokens: &mut Tokens<'_, 'a>, line: usize) {
        let Some(SourceMessage { message, marks, .. }) = self.messages.last_mut() else {
            return;
        };
        let name = tokens.word().ok();
        match name.ok_or(Unreadable).and_then(|name| signal(name, tokens)) {
            Ok((signal, multiplexed)) => {
                message.signals.push(signal);
                marks.push(Mark { line, multiplexed });
            }
            Err(Unreadable) => {
                let message = message.name.clone();
                self.warn(line, Some(&message), name, WarningKind::Unreadable);
            }
        }
    }

    /// `CM_ SG_ 256 Name "text"` or `CM_ BO_ 256 "text"`; the comments of other objects are not
    /// kept. Some files leave out `BO_`, or the name of the signal: the message is meant.
    fn comment(&mut self, tokens: &mut Tokens<'_, 'a>) -> Parsed<()> {
        match tokens.peek() {
            Some(Token::Word("SG_" | "BO_")) => {
                tokens.next();
            }
            Some(Token::Word(id)) if integer::<u32>(id).is_some() => {}
            _ => return Ok(()),
        }
        let id = tokens.message_id()?;
        if let Some(Token::Word(name)) = tokens.peek() {
            tokens.next();
            self.signal_comments
                .insert((id, name), unescape(tokens.text()?));
        } else {
            self.message_comments.insert(id, unescape(tokens.text()?));
        }
        Ok(())
    }

    /// `VAL_ 256 Name 0 "Off" 1 "On"`, or the name of a table instead of the labels.
    fn value_labels(&mut self, tokens: &mut Tokens<'_, 'a>) -> Parsed<()> {
        let variable = matches!(tokens.peek(), Some(Token::Word(w)) if integer::<u32>(w).is_none());
        if variable {
            // Labels of an environment variable.
            return Ok(());
        }
        let key = tokens.signal_key()?;
        if let [Token::Word(table)] = tokens.0 {
            // A lone number is a label cut short.
            if integer::<i128>(table).is_none() {
                self.label_tables.insert(key, table);
                return Ok(());
            }
        }
        let (labels, result) = tokens.labels();
        self.labels.insert(key, labels);
        result
    }

    /// `VAL_TABLE_ Name 0 "Off" 1 "On"`
    fn value_table(&mut self, tokens: &mut Tokens<'_, 'a>) -> Parsed<()> {
        let name = tokens.word()?;
        let (labels, result) = tokens.labels();
        self.tables.insert(name, labels);
        result
    }

    /// `BA_ "Name" BO_ 256 value`; the attributes of other objects are not kept, except the
    /// full names of signals.
    fn attribute(&mut self, tokens: &mut Tokens<'_, 'a>) -> Parsed<()> {
        let name = tokens.text()?;
        match tokens.peek() {
            Some(Token::Word("BO_")) => {
                let _ = tokens.word();
                let id = tokens.message_id()?;
                let value = tokens.value()?;
                if name == "SystemMessageLongSymbol" && !value.is_empty() {
                    self.long_message_names.insert(id, unescape(value));
                }
                self.attributes.insert((id, name), value);
            }
            Some(Token::Word("SG_")) if name == "SystemSignalLongSymbol" => {
                let _ = tokens.word();
                let key = tokens.signal_key()?;
                let value = tokens.value()?;
                if !value.is_empty() {
                    self.long_signal_names.insert(key, unescape(value));
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// `BA_DEF_ BO_ "Name" ENUM "A","B"`; only the enumerations need their definition.
    fn attribute_definition(&mut self, tokens: &mut Tokens<'_, 'a>) -> Parsed<()> {
        if tokens.peek() != Some(Token::Word("BO_")) {
            return Ok(());
        }
        let _ = tokens.word();
        let name = tokens.text()?;
        if tokens.peek() == Some(Token::Word("ENUM")) {
            let _ = tokens.word();
            let mut values = Vec::new();
            while !tokens.0.is_empty() {
                values.push(tokens.value()?);
                tokens.skip(',');
            }
            self.attribute_enums.insert(name, values);
        }
        Ok(())
    }

    /// `BA_DEF_DEF_ "Name" value`
    fn attribute_default(&mut self, tokens: &mut Tokens<'_, 'a>) -> Parsed<()> {
        let name = tokens.text()?;
        self.attribute_defaults.insert(name, tokens.value()?);
        Ok(())
    }

    /// `SIG_VALTYPE_ 256 Name : 1`, where some tools leave the colon out.
    fn float_type(&mut self, tokens: &mut Tokens<'_, 'a>) -> Parsed<()> {
        let key = tokens.signal_key()?;
        tokens.skip(':');
        let value_type = match tokens.word()? {
            "0" => return Ok(()),
            "1" => ValueType::Float32,
            "2" => ValueType::Float64,
            _ => return Err(Unreadable),
        };
        self.floats.insert(key, value_type);
        Ok(())
    }

    /// `SG_MUL_VAL_ 256 Name Multiplexor 0-5, 8-8`
    fn extended_multiplexing(&mut self, tokens: &mut Tokens<'_, 'a>) -> Parsed<()> {
        let key = tokens.signal_key()?;
        let multiplexor = tokens.word()?;
        let mut values = Vec::new();
        while !tokens.0.is_empty() {
            let range = tokens.joined_words();
            let (first, last) = range.split_once('-').unwrap_or((&range, &range));
            let first = integer::<u64>(first).ok_or(Unreadable)?;
            let last = integer::<u64>(last).ok_or(Unreadable)?;
            if last < first {
                return Err(Unreadable);
            }
            values.push(first..=last);
            if !tokens.skip(',') && !tokens.0.is_empty() {
                return Err(Unreadable);
            }
        }
        if values.is_empty() {
            return Err(Unreadable);
        }
        self.mux_lines
            .entry(key)
            .or_default()
            .push((multiplexor, values));
        Ok(())
    }
}

/// `Name m0 : 8|16@1+ (0.1,-40) [0|100] "unit" Node,Node`, from after the name.
///
/// The position and the scaling must be there and right, since a wrong guess would show wrong
/// values. The rest only describes the signal: what is missing or odd is left empty.
fn signal(name: &str, tokens: &mut Tokens<'_, '_>) -> Parsed<(Signal, Multiplexing)> {
    let mark = tokens.joined_words();
    let value = mark.strip_suffix('M').unwrap_or(&mark);
    let is_multiplexor = value.len() < mark.len();
    let multiplexed = if value.is_empty() {
        Multiplexing::None
    } else {
        value
            .strip_prefix('m')
            .and_then(integer)
            .map_or(Multiplexing::Unknown, Multiplexing::Value)
    };
    tokens.expect(':')?;
    let start_bit = tokens.integer()?;
    tokens.expect('|')?;
    let length = tokens.integer()?;
    tokens.expect('@')?;
    let (byte_order, value_type) = match tokens.joined_words().as_str() {
        "1+" => (ByteOrder::Intel, ValueType::Unsigned),
        "1-" => (ByteOrder::Intel, ValueType::Signed),
        "0+" => (ByteOrder::Motorola, ValueType::Unsigned),
        "0-" => (ByteOrder::Motorola, ValueType::Signed),
        _ => return Err(Unreadable),
    };
    tokens.expect('(')?;
    let factor = tokens.number()?;
    tokens.expect(',')?;
    let offset = tokens.number()?;
    tokens.expect(')')?;

    let signal = Signal {
        name: name.to_owned(),
        start_bit,
        length,
        byte_order,
        value_type,
        factor,
        offset,
        range: tokens.range(),
        unit: tokens.text().map(unescape).unwrap_or_default(),
        receivers: tokens.nodes().collect(),
        comment: None,
        labels: Vec::new(),
        is_multiplexor,
        multiplexed: None,
        decodable: true,
    };
    Ok((signal, multiplexed))
}

/// Identifier written in the file. Some tools forget the flag of extended identifiers, so one
/// that does not fit in 11 bits is extended too.
fn can_id(raw: u32) -> Option<CanId> {
    if raw & EXTENDED_FLAG != 0 {
        return CanId::extended(raw & CanId::MAX_EXTENDED).ok();
    }
    match u16::try_from(raw) {
        Ok(raw) if raw <= CanId::MAX_STANDARD => CanId::standard(raw).ok(),
        _ => CanId::extended(raw).ok(),
    }
}

/// Free text of the file, where quotes are written `\"`.
fn unescape(text: &str) -> String {
    text.replace("\\\"", "\"")
}

fn integer<T: TryFrom<i128>>(word: &str) -> Option<T> {
    T::try_from(word.parse::<i128>().ok()?).ok()
}

struct Tokens<'t, 'a>(&'t [Token<'a>]);

impl<'a> Tokens<'_, 'a> {
    fn peek(&self) -> Option<Token<'a>> {
        self.0.first().copied()
    }

    fn next(&mut self) -> Option<Token<'a>> {
        let (first, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(*first)
    }

    fn word(&mut self) -> Parsed<&'a str> {
        match self.next() {
            Some(Token::Word(word)) => Ok(word),
            _ => Err(Unreadable),
        }
    }

    /// The next words glued together: `1 +` and `1+` are the same.
    fn joined_words(&mut self) -> String {
        let mut words = String::new();
        while let Some(Token::Word(word)) = self.peek() {
            words.push_str(word);
            self.next();
        }
        words
    }

    fn text(&mut self) -> Parsed<&'a str> {
        match self.peek() {
            Some(Token::Text(text)) => {
                self.next();
                Ok(text)
            }
            _ => Err(Unreadable),
        }
    }

    /// An attribute value, quoted or not.
    fn value(&mut self) -> Parsed<&'a str> {
        match self.next() {
            Some(Token::Word(value) | Token::Text(value)) => Ok(value),
            _ => Err(Unreadable),
        }
    }

    fn integer<T: TryFrom<i128>>(&mut self) -> Parsed<T> {
        integer(self.word()?).ok_or(Unreadable)
    }

    fn number(&mut self) -> Parsed<f64> {
        let number: f64 = self.word()?.parse().map_err(|_| Unreadable)?;
        if number.is_finite() {
            Ok(number)
        } else {
            Err(Unreadable)
        }
    }

    fn expect(&mut self, punctuation: char) -> Parsed<()> {
        if self.skip(punctuation) {
            Ok(())
        } else {
            Err(Unreadable)
        }
    }

    /// Skips `punctuation` if it comes next; returns whether it did.
    fn skip(&mut self, punctuation: char) -> bool {
        let found = self.peek() == Some(Token::Punctuation(punctuation));
        if found {
            self.next();
        }
        found
    }

    fn message_id(&mut self) -> Parsed<CanId> {
        can_id(self.integer()?).ok_or(Unreadable)
    }

    fn signal_key(&mut self) -> Parsed<SignalKey<'a>> {
        Ok((self.message_id()?, self.word()?))
    }

    /// `[minimum|maximum]`, where `[0|0]` means "not specified". Skips it even if it is odd.
    fn range(&mut self) -> Option<(f64, f64)> {
        if !self.skip('[') {
            return None;
        }
        let (min, _, max) = (self.number(), self.skip('|'), self.number());
        while !matches!(self.peek(), None | Some(Token::Text(_))) {
            if self.skip(']') {
                break;
            }
            self.next();
        }
        match (min, max) {
            (Ok(min), Ok(max)) if min != 0.0 || max != 0.0 => Some((min, max)),
            _ => None,
        }
    }

    /// The nodes named by the remaining words, separated by commas or spaces.
    fn nodes(&self) -> impl Iterator<Item = String> {
        self.0.iter().filter_map(|token| match token {
            Token::Word(name) if *name != NO_NODE => Some((*name).to_owned()),
            _ => None,
        })
    }

    /// The remaining `0 "Off" 1 "On"`: the labels read, and whether all of them could be.
    fn labels(&mut self) -> (Vec<ValueLabel>, Parsed<()>) {
        let mut labels = Vec::new();
        let mut result = Ok(());
        while !self.0.is_empty() {
            let raw = self.word().ok().and_then(label_number);
            match (raw, self.text()) {
                (Some(raw), Ok(text)) => labels.push(ValueLabel {
                    raw,
                    text: unescape(text),
                }),
                _ => result = Err(Unreadable),
            }
        }
        (labels, result)
    }
}

/// Raw value of a label; some tools write `1.0` for 1.
fn label_number(word: &str) -> Option<i128> {
    let whole = word
        .split_once('.')
        .filter(|(_, decimals)| decimals.bytes().all(|b| b == b'0'))
        .map_or(word, |(whole, _)| whole);
    integer(whole)
}
