//! Tests for `Database::parse`.
#![allow(clippy::single_range_in_vec_init)]

use busgenius_core::CanId;
use busgenius_dbc::{
    ByteOrder, Database, IdMatch, Message, Multiplexed, Signal, ValueType, WarningKind,
};

const DEMO: &str = include_str!("fixtures/demo.dbc");
const EXTENDED_MUX: &str = include_str!("fixtures/extended_mux.dbc");
const J1939: &str = include_str!("fixtures/j1939.dbc");

const HEADER: &str = "VERSION \"\"\n\nBS_:\n\nBU_: A\n\n";

fn parse(text: &str) -> Database {
    Database::parse(text.as_bytes()).unwrap()
}

/// A database made of `body` after a minimal header.
fn parse_body(body: &str) -> Database {
    parse(&format!("{HEADER}{body}"))
}

fn message<'a>(database: &'a Database, name: &str) -> &'a Message {
    database.messages.iter().find(|m| m.name == name).unwrap()
}

fn signal<'a>(message: &'a Message, name: &str) -> &'a Signal {
    message.signals.iter().find(|s| s.name == name).unwrap()
}

fn warnings(database: &Database) -> Vec<(Option<&str>, WarningKind)> {
    database
        .warnings
        .iter()
        .map(|w| (w.signal.as_deref(), w.kind))
        .collect()
}

#[test]
fn file_and_message_information() {
    let db = parse(DEMO);
    assert_eq!(db.version, "demo 1.0");
    assert_eq!(db.nodes, ["Engine", "Gearbox", "Display"]);
    assert_eq!(db.messages.len(), 4);
    assert_eq!(db.warnings, []);

    let engine = message(&db, "EngineData");
    assert_eq!(engine.id, CanId::standard(0x100).unwrap());
    assert_eq!(engine.id_match, IdMatch::Exact);
    assert_eq!(engine.length, 8);
    assert_eq!(engine.transmitter.as_deref(), Some("Engine"));
    assert_eq!(engine.cycle_time_ms, Some(10));
    assert_eq!(
        engine.comment.as_deref(),
        Some("Main engine values,\nsent by the \"Engine\" node.")
    );

    let position = message(&db, "Position");
    assert_eq!(position.id, CanId::extended(0x18FE_F1FE).unwrap());
    assert_eq!(position.cycle_time_ms, None);
    assert_eq!(position.comment, None);
}

#[test]
fn signal_information() {
    let db = parse(DEMO);
    let engine = message(&db, "EngineData");

    let speed = signal(engine, "EngineSpeed");
    assert_eq!((speed.start_bit, speed.length), (0, 16));
    assert_eq!(speed.byte_order, ByteOrder::Intel);
    assert_eq!(speed.value_type, ValueType::Unsigned);
    assert_eq!((speed.factor, speed.offset), (0.25, 0.0));
    assert_eq!(speed.range, Some((0.0, 16383.75)));
    assert_eq!(speed.unit, "rpm");
    assert_eq!(speed.receivers, ["Display", "Gearbox"]);
    assert_eq!(speed.comment.as_deref(), Some("Crankshaft speed."));
    assert!(speed.decodable);

    let torque = signal(engine, "Torque");
    assert_eq!(torque.value_type, ValueType::Signed);
    assert_eq!(torque.range, None);

    let angle = signal(message(&db, "GearboxData"), "ShaftAngle");
    assert_eq!(angle.byte_order, ByteOrder::Motorola);
    assert_eq!(angle.start_bit, 19);
    assert!(angle.receivers.is_empty());
}

#[test]
fn float_types() {
    let db = parse(DEMO);
    let rate = signal(message(&db, "Diagnostic"), "FuelRate");
    assert_eq!(rate.value_type, ValueType::Float32);
    let latitude = signal(message(&db, "Position"), "Latitude");
    assert_eq!(latitude.value_type, ValueType::Float64);
}

#[test]
fn value_labels() {
    let db = parse(DEMO);
    let state = signal(message(&db, "EngineData"), "EngineState");
    let labels: Vec<_> = state
        .labels
        .iter()
        .map(|l| (l.raw, l.text.as_str()))
        .collect();
    // -1 on two unsigned bits is 3.
    assert_eq!(
        labels,
        [
            (0, "Off"),
            (1, "Cranking"),
            (2, "Running"),
            (3, "Not available")
        ]
    );
}

#[test]
fn negative_labels_depend_on_the_signal() {
    let db = parse_body(concat!(
        "BO_ 1 Msg: 8 A\n",
        " SG_ Word : 0|32@1+ (1,0) [0|0] \"\" A\n",
        " SG_ Byte : 32|8@1- (1,0) [0|0] \"\" A\n",
        " SG_ Small : 40|8@1+ (1,0) [0|0] \"\" A\n\n",
        "VAL_ 1 Word -1 \"NA\" -16777217 \"Error\" ;\n",
        "VAL_ 1 Byte -1 \"NA\" ;\n",
        "VAL_ 1 Small -200 \"Impossible\" ;\n",
    ));
    let raws = |name: &str| -> Vec<i128> {
        let labels = &signal(&db.messages[0], name).labels;
        labels.iter().map(|l| l.raw).collect()
    };
    assert_eq!(raws("Word"), [0xFFFF_FFFF, 0xFEFF_FFFF]);
    assert_eq!(raws("Byte"), [-1]);
    assert_eq!(raws("Small"), [-200]);
}

#[test]
fn simple_multiplexing() {
    let db = parse(DEMO);
    let diagnostic = message(&db, "Diagnostic");
    let conditions: Vec<_> = diagnostic
        .signals
        .iter()
        .map(|s| {
            let values = s.multiplexed.as_ref().map(|m| {
                assert_eq!(m.multiplexor, 0);
                m.values.clone()
            });
            (s.name.as_str(), s.is_multiplexor, values)
        })
        .collect();
    // "Spare" is declared twice, under two values: both are kept.
    assert_eq!(
        conditions,
        [
            ("Page", true, None),
            ("OilPressure", false, Some(vec![0..=0])),
            ("Spare", false, Some(vec![0..=0])),
            ("FuelRate", false, Some(vec![1..=1])),
            ("Spare", false, Some(vec![2..=2])),
            ("Counter", false, None),
        ]
    );
}

#[test]
fn extended_multiplexing() {
    let db = parse(EXTENDED_MUX);
    assert_eq!(db.warnings, []);
    let nested = message(&db, "Nested");
    let condition = |name: &str| signal(nested, name).multiplexed.clone();
    let when = |multiplexor, values| {
        Some(Multiplexed {
            multiplexor,
            values,
        })
    };
    assert_eq!(condition("Service"), None);
    assert_eq!(condition("Item"), when(0, vec![1..=1]));
    assert_eq!(condition("Voltage"), when(1, vec![0..=0, 10..=19]));
    assert_eq!(condition("Current"), when(1, vec![3..=3]));
    assert_eq!(condition("Raw"), when(0, vec![2..=2, 5..=7]));
    assert!(signal(nested, "Service").is_multiplexor);
    assert!(signal(nested, "Item").is_multiplexor);
    assert!(!signal(nested, "Raw").is_multiplexor);
}

#[test]
fn signals_sharing_a_name_keep_their_own_extended_values() {
    let db = parse_body(concat!(
        "BO_ 1 Msg: 8 A\n",
        " SG_ Mux M : 0|8@1+ (1,0) [0|0] \"\" A\n",
        " SG_ Crc m0 : 8|8@1+ (1,0) [0|0] \"\" A\n",
        " SG_ Crc m3 : 16|8@1+ (1,0) [0|0] \"\" A\n\n",
        "SG_MUL_VAL_ 1 Crc Mux 0-1;\n",
        "SG_MUL_VAL_ 1 Crc Mux 3-4;\n",
    ));
    let values: Vec<_> = db.messages[0].signals[1..]
        .iter()
        .map(|s| s.multiplexed.as_ref().unwrap().values.clone())
        .collect();
    assert_eq!(values, [[0..=1], [3..=4]]);
}

#[test]
fn j1939_messages_match_on_the_pgn() {
    let db = parse(J1939);
    // Set by index on the first message, overridden on the second. The third has the default
    // value, but PGNs only exist in extended identifiers.
    assert_eq!(message(&db, "EEC1").id_match, IdMatch::J1939Pgn);
    assert_eq!(message(&db, "Proprietary").id_match, IdMatch::Exact);
    assert_eq!(message(&db, "Standard").id_match, IdMatch::Exact);
}

#[test]
fn j1939_as_default_format() {
    let db = parse(&J1939.replace("BA_ \"VFrameFormat\" BO_ 2566834686 1;\n", ""));
    assert_eq!(message(&db, "Proprietary").id_match, IdMatch::J1939Pgn);
}

#[test]
fn encodings_and_line_ends() {
    let expected = parse(DEMO);
    let windows_1252: Vec<u8> = DEMO
        .chars()
        .map(|c| u8::try_from(u32::from(c)).unwrap())
        .collect();
    assert_eq!(Database::parse(&windows_1252).unwrap(), expected);

    let with_bom = format!("\u{FEFF}{DEMO}");
    assert_eq!(parse(&with_bom), expected);

    let crlf = parse(&DEMO.replace('\n', "\r\n"));
    assert_eq!(crlf, expected);
    assert_eq!(parse(&DEMO.replace('\n', "\r")), expected);

    let utf_16: Vec<u8> = "\u{FEFF}"
        .chars()
        .chain(DEMO.chars())
        .flat_map(|c| u16::try_from(u32::from(c)).unwrap().to_le_bytes())
        .collect();
    assert_eq!(Database::parse(&utf_16).unwrap(), expected);
}

#[test]
fn impossible_ids_skip_the_message_and_its_signals() {
    let db = parse_body(concat!(
        "BO_ 1 First: 8 A\n\n",
        "BO_ 536870912 Bad: 8 A\n",
        " SG_ Lost : 0|8@1+ (1,0) [0|0] \"\" A\n",
    ));
    assert_eq!(db.messages.len(), 1);
    assert_eq!(db.messages[0].signals, []);
    assert_eq!(warnings(&db), [(None, WarningKind::InvalidId)]);
    assert_eq!(
        db.warnings[0].to_string(),
        "line 9: Bad: id over 29 bits, message ignored"
    );
}

#[test]
fn signals_without_message_are_skipped() {
    let db = parse_body(concat!(
        "BO_ 3221225472 VECTOR__INDEPENDENT_SIG_MSG: 0 Vector__XXX\n",
        " SG_ Lost : 0|8@1+ (1,0) [0|0] \"\" A\n\n",
        "BO_ 1 Msg: 8 Vector__XXX\n",
    ));
    assert_eq!(db.messages.len(), 1);
    assert_eq!(db.messages[0].transmitter, None);
    assert_eq!(db.warnings, []);
}

#[test]
fn unusable_layouts_are_kept_with_a_warning() {
    let db = parse_body(concat!(
        "BO_ 1 Msg: 2 A\n",
        " SG_ IntelFits : 8|8@1+ (1,0) [0|0] \"\" A\n",
        " SG_ IntelOut : 9|8@1+ (1,0) [0|0] \"\" A\n",
        " SG_ MotorolaFits : 7|16@0+ (1,0) [0|0] \"\" A\n",
        " SG_ MotorolaOut : 6|16@0+ (1,0) [0|0] \"\" A\n",
        " SG_ Empty : 0|0@1+ (1,0) [0|0] \"\" A\n",
        " SG_ Long : 0|65@1+ (1,0) [0|0] \"\" A\n",
        " SG_ HalfFloat : 0|16@1- (1,0) [0|0] \"\" A\n\n",
        "SIG_VALTYPE_ 1 HalfFloat : 1;\n",
    ));
    assert_eq!(
        warnings(&db),
        [
            (Some("IntelOut"), WarningKind::OutsideMessage),
            (Some("MotorolaOut"), WarningKind::OutsideMessage),
            (Some("Empty"), WarningKind::UnsupportedLength),
            (Some("Long"), WarningKind::UnsupportedLength),
            (Some("HalfFloat"), WarningKind::FloatLength),
        ]
    );
    let decodable: Vec<_> = db.messages[0]
        .signals
        .iter()
        .filter(|s| s.decodable)
        .map(|s| s.name.as_str())
        .collect();
    assert_eq!(decodable, ["IntelFits", "MotorolaFits"]);
    assert_eq!(
        db.warnings[0].to_string(),
        "line 9: Msg.IntelOut: some bits are outside the message"
    );
}

#[test]
fn broken_multiplexing_is_a_warning() {
    let missing = parse_body(concat!(
        "BO_ 1 Msg: 8 A\n",
        " SG_ Alone m0 : 0|8@1+ (1,0) [0|0] \"\" A\n",
    ));
    let expected = [(Some("Alone"), WarningKind::InvalidMultiplexing)];
    assert_eq!(warnings(&missing), expected);
    assert!(!missing.messages[0].signals[0].decodable);

    let circular = parse_body(concat!(
        "BO_ 1 Msg: 8 A\n",
        " SG_ X m0M : 0|8@1+ (1,0) [0|0] \"\" A\n",
        " SG_ Y m0M : 8|8@1+ (1,0) [0|0] \"\" A\n\n",
        "SG_MUL_VAL_ 1 X Y 0-0;\n",
        "SG_MUL_VAL_ 1 Y X 0-0;\n",
    ));
    assert_eq!(circular.warnings.len(), 2);
    assert_eq!(circular.messages[0].signals[0].multiplexed, None);
}

#[test]
fn duplicate_ids_are_a_warning() {
    let db = parse_body("BO_ 1 First: 8 A\n\nBO_ 1 Second: 8 A\n\nBO_ 2147483649 Other: 8 A\n");
    // The last one has the same number but in extended format.
    assert_eq!(warnings(&db), [(None, WarningKind::DuplicateId)]);
    assert_eq!(db.warnings[0].message.as_deref(), Some("Second"));
    assert_eq!(db.messages.len(), 3);
}
