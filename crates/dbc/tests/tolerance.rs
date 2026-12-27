//! Files written in unusual ways, or damaged: `Database::parse` reads all it can.
#![allow(clippy::single_range_in_vec_init)]

use busgenius_dbc::{Database, DbcError, IdMatch, Message, Signal, ValueType, WarningKind};

const FIXTURES: [&str; 3] = [
    include_str!("fixtures/demo.dbc"),
    include_str!("fixtures/extended_mux.dbc"),
    include_str!("fixtures/j1939.dbc"),
];

fn parse(text: &str) -> Database {
    Database::parse(text.as_bytes()).unwrap()
}

fn message<'a>(database: &'a Database, name: &str) -> &'a Message {
    database.messages.iter().find(|m| m.name == name).unwrap()
}

fn signal<'a>(message: &'a Message, name: &str) -> &'a Signal {
    message.signals.iter().find(|s| s.name == name).unwrap()
}

/// Line, message, signal and kind of each warning.
fn warnings(database: &Database) -> Vec<(usize, Option<&str>, Option<&str>, WarningKind)> {
    database
        .warnings
        .iter()
        .map(|w| (w.line, w.message.as_deref(), w.signal.as_deref(), w.kind))
        .collect()
}

#[test]
fn an_unreadable_line_only_loses_itself() {
    let db = parse(concat!(
        "BO_ 1 First: 8 A\n",
        " SG_ Before : 0|8@1+ (1,0) [0|0] \"\" A\n",
        " SG_ Bad : 8|8@2+ (1,0) [0|0] \"\" A\n",
        " SG_ NoFactor : 8|8@1+ [0|0] \"\" A\n",
        " SG_ After : 16|8@1+ (1,0) [0|0] \"\" A\n",
        "BO_ what is this\n",
        " SG_ Orphan : 0|8@1+ (1,0) [0|0] \"\" A\n",
        "BO_ 2 Second: 8 A\n",
        " SG_ Last : 0|8@1+ (1,0) [0|0] \"\" A\n",
    ));
    let names: Vec<Vec<&str>> = db
        .messages
        .iter()
        .map(|m| m.signals.iter().map(|s| s.name.as_str()).collect())
        .collect();
    // "Orphan" does not end up in the message above.
    assert_eq!(names, [vec!["Before", "After"], vec!["Last"]]);
    assert_eq!(
        warnings(&db),
        [
            (3, Some("First"), Some("Bad"), WarningKind::Unreadable),
            (4, Some("First"), Some("NoFactor"), WarningKind::Unreadable),
            (6, None, None, WarningKind::Unreadable),
        ]
    );
}

#[test]
fn missing_closing_quotes_do_not_swallow_the_next_statements() {
    let db = parse(concat!(
        "BO_ 1 Msg: 8 A\n",
        " SG_ X : 0|8@1+ (1,0) [0|0] \"rpm A\n",
        " SG_ Y : 8|8@1+ (1,0) [0|0] \"rpm\" A\n",
        "CM_ BO_ 1 \"No end;\n",
        "CM_ SG_ 1 Y \"Fine\";\n",
        "VAL_ 1 Y 0 \"Off\" 1 \"On ;\n",
        "VAL_ 1 X 0 \"Zero\" ;\n",
    ));
    let msg = message(&db, "Msg");
    assert_eq!(msg.signals.len(), 2);
    assert_eq!(signal(msg, "X").unit, "");
    assert_eq!(signal(msg, "X").labels.len(), 1);
    assert_eq!(signal(msg, "Y").comment.as_deref(), Some("Fine"));
    assert_eq!(signal(msg, "Y").labels[0].text, "Off");
}

#[test]
fn quotes_inside_comments() {
    let db = parse(concat!(
        "BO_ 1 A: 8 N\n\nBO_ 2 B: 8 N\n\nBO_ 3 C: 8 N\n\nBO_ 4 D: 8 N\n\n",
        "CM_ BO_ 1 \"The \"fast\" one, 5\" long\";\n",
        "CM_ BO_ 2 \"Copied from:\nBO_ 9 Old: 8 N\nand changed\";\n",
        "CM_ BO_ 3 \"C:\\dbc\\\";\n",
        "CM_ BO_ 4 \"// not a comment; /* nor this */\";\n",
    ));
    assert_eq!(db.warnings, []);
    let comments: Vec<_> = db
        .messages
        .iter()
        .map(|m| m.comment.as_deref().unwrap())
        .collect();
    assert_eq!(
        comments,
        [
            "The \"fast\" one, 5\" long",
            "Copied from:\nBO_ 9 Old: 8 N\nand changed",
            "C:\\dbc\\",
            "// not a comment; /* nor this */",
        ]
    );
}

#[test]
fn spacing_and_optional_parts() {
    let db = parse(concat!(
        "/* Written\n   by hand */\n",
        "BO_ 1 Msg : 8\n",
        "\tSG_ Tight:0|8@1+(1,0)[0|0]\"V\"A,B // comment\n",
        "SG_ Wide  m 1  :  8 | 8 @ 1 - ( 1e-1 , +2. ) [ 0 | 1E+2 ]  \"\"  A  B\n",
        "\n",
        " SG_ Short M : 16|8@0+ (.5,0)\n",
        " SG_ 2017_é : 24|8@1+ (1,0) [|] \"\" Vector__XXX\n",
        "SIG_VALTYPE_ 1 Short 0;\n",
        "CM_ 1 \"No BO_\";",
    ));
    assert_eq!(db.warnings, []);
    let msg = message(&db, "Msg");
    assert_eq!(msg.transmitter, None);
    assert_eq!(msg.comment.as_deref(), Some("No BO_"));
    let tight = signal(msg, "Tight");
    assert_eq!((tight.unit.as_str(), tight.receivers.len()), ("V", 2));
    let wide = signal(msg, "Wide");
    assert_eq!((wide.factor, wide.offset), (0.1, 2.0));
    assert_eq!(wide.range, Some((0.0, 100.0)));
    assert_eq!(wide.value_type, ValueType::Signed);
    assert_eq!(wide.receivers, ["A", "B"]);
    assert_eq!(wide.multiplexed.as_ref().unwrap().values, [1..=1]);
    assert_eq!(signal(msg, "Short").range, None);
    assert!(signal(msg, "2017_é").receivers.is_empty());
}

#[test]
fn long_names_of_vector_tools() {
    let db = parse(concat!(
        "BO_ 1 A_message_name_over_32_character: 8 A\n",
        " SG_ Selector_name_over_32_characters M : 0|8@1+ (1,0) [0|0] \"\" A\n",
        " SG_ Value m1 : 8|8@1+ (1,0) [0|0] \"\" A\n",
        "BA_ \"SystemMessageLongSymbol\" BO_ 1 \"A_message_name_over_32_characters_long\";\n",
        "BA_ \"SystemSignalLongSymbol\" SG_ 1 Selector_name_over_32_characters ",
        "\"Selector_name_over_32_characters_long\";\n",
        "VAL_ 1 Selector_name_over_32_characters 1 \"One\" ;\n",
        "SG_MUL_VAL_ 1 Value Selector_name_over_32_characters 1-2;\n",
    ));
    assert_eq!(db.warnings, []);
    let msg = message(&db, "A_message_name_over_32_characters_long");
    let selector = signal(msg, "Selector_name_over_32_characters_long");
    assert_eq!(selector.labels.len(), 1);
    let value = signal(msg, "Value").multiplexed.as_ref().unwrap();
    assert_eq!((value.multiplexor, &value.values[..]), (0, &[1..=2][..]));
}

#[test]
fn labels_from_a_table() {
    let db = parse(concat!(
        "VAL_TABLE_ OnOff 1.0 \"On\" 0 \"Off\" 0.5 \"Half\" ;\n",
        "BO_ 1 Msg: 8 A\n",
        " SG_ X : 0|8@1+ (1,0) [0|0] \"\" A\n",
        "VAL_ 1 X OnOff ;\n",
        "VAL_ SomeVariable 0 \"Off\" ;\n",
    ));
    let labels = &signal(message(&db, "Msg"), "X").labels;
    let labels: Vec<_> = labels.iter().map(|l| (l.raw, l.text.as_str())).collect();
    assert_eq!(labels, [(1, "On"), (0, "Off")]);
    // 0.5 cannot be a raw value.
    assert_eq!(warnings(&db), [(1, None, None, WarningKind::Unreadable)]);
}

#[test]
fn odd_attributes() {
    let db = parse(concat!(
        "BO_ 2566834686 Msg: 8 A\n\n",
        "BA_DEF_ BO_ \"GenMsgSendType\" ENU;\n",
        "BA_DEF_ BO_ \"Receivable\" BOOL False True;\n",
        "BA_ \"Text\" Unquoted;\n",
        "BA_ \"GenMsgCycleTime\" BO_ 2566834686 100;\n",
        "BA_ \"VFrameFormat\" BO_ 2566834686 \"J1939PG\";\n",
        "NEW_KEYWORD_ 12 anything \"at all\";\n",
    ));
    assert_eq!(db.warnings, []);
    assert_eq!(db.messages[0].cycle_time_ms, Some(100));
    assert_eq!(db.messages[0].id_match, IdMatch::J1939Pgn);
}

#[test]
fn a_mark_without_number_keeps_the_signal() {
    let db = parse(concat!(
        "BO_ 1 Msg: 8 A\n",
        " SG_ Mux M : 0|8@1+ (1,0) [0|0] \"\" A\n",
        " SG_ X m : 8|8@1+ (1,0) [0|0] \"\" A\n",
    ));
    let kind = WarningKind::InvalidMultiplexing;
    assert_eq!(warnings(&db), [(3, Some("Msg"), Some("X"), kind)]);
    assert!(!db.messages[0].signals[1].decodable);
}

#[test]
fn other_files_are_refused() {
    let not_dbc: [&[u8]; 4] = [b"", b"\n\n", b"{\"a\": [1, 2]}", b"\x89PNG\r\n\x1A\n\0\0\0"];
    for content in not_dbc {
        assert_eq!(Database::parse(content), Err(DbcError::NotDbc));
    }
}

/// Cuts and damages the fixtures at every byte: nothing panics, and nothing but the damaged
/// statement and those that refer to it is lost.
#[test]
fn damaged_files_never_panic() {
    for text in FIXTURES {
        let content = text.as_bytes();
        let messages = parse(text).messages.len();
        for position in 0..content.len() {
            let _ = Database::parse(&content[..position]);
            for byte in [b'"', b'\n', b';', b'\\', 0xFF] {
                let mut damaged = content.to_vec();
                damaged[position] = byte;
                let db = Database::parse(&damaged).unwrap();
                assert!(
                    db.messages.len() + 1 >= messages,
                    "{} messages left with {byte:#x} at byte {position}",
                    db.messages.len()
                );
            }
        }
    }
}
