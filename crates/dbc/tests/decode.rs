//! Tests for `Database::message_for` and `Message::decode`.

use busgenius_core::{CanFrame, CanId};
use busgenius_dbc::{Database, RawValue, Value};

const DEMO: &str = include_str!("fixtures/demo.dbc");
const EXTENDED_MUX: &str = include_str!("fixtures/extended_mux.dbc");
const J1939: &str = include_str!("fixtures/j1939.dbc");

fn parse(text: &str) -> Database {
    Database::parse(text.as_bytes()).unwrap()
}

fn standard(id: u16, data: &[u8]) -> CanFrame {
    CanFrame::classic(CanId::standard(id).unwrap(), data).unwrap()
}

fn extended(id: u32, data: &[u8]) -> CanFrame {
    CanFrame::classic(CanId::extended(id).unwrap(), data).unwrap()
}

fn name_for<'a>(db: &'a Database, frame: &CanFrame) -> Option<&'a str> {
    db.message_for(frame).map(|m| m.name.as_str())
}

/// Name and value of the signals present in `frame`.
fn decode<'a>(db: &'a Database, frame: &CanFrame) -> Vec<(&'a str, Option<Value<'a>>)> {
    let decoded = db.message_for(frame).unwrap().decode(frame);
    decoded
        .iter()
        .map(|d| (d.signal.name.as_str(), d.value))
        .collect()
}

fn physical<'a>(db: &'a Database, frame: &CanFrame) -> Vec<(&'a str, f64)> {
    decode(db, frame)
        .into_iter()
        .map(|(name, value)| (name, value.unwrap().physical))
        .collect()
}

/// Physical value of a signal alone in a message, declared as `layout`.
fn single(layout: &str, data: &[u8]) -> Option<f64> {
    let db = parse(&format!("BO_ 1 M: 8 A\n SG_ S : {layout} [0|0] \"\" A\n"));
    decode(&db, &standard(1, data))[0].1.map(|v| v.physical)
}

#[test]
fn intel_signals() {
    // Speed 0x1F40, temperature 90, torque 0xF9C (-100) on 12 bits, state 2.
    let frame = standard(0x100, &[0x40, 0x1F, 0x5A, 0x9C, 0x2F, 0, 0, 0]);
    let db = parse(DEMO);
    assert_eq!(
        physical(&db, &frame),
        [
            ("EngineSpeed", 2000.0),
            ("CoolantTemp", 50.0),
            ("Torque", -50.0),
            ("EngineState", 2.0),
        ]
    );
    let state = decode(&db, &frame)[3].1.unwrap();
    assert_eq!(state.raw, RawValue::Integer(2));
    assert_eq!(state.label, Some("Running"));
}

#[test]
fn motorola_signals() {
    // Speed 0x1F40, angle 0xC18 (-1000) on 12 bits from the middle of byte 2, gear 3.
    let frame = standard(0x200, &[0x1F, 0x40, 0x0C, 0x18, 3, 0, 0, 0]);
    assert_eq!(
        physical(&parse(DEMO), &frame),
        [
            ("OutputSpeed", 1000.0),
            ("ShaftAngle", -100.0),
            ("Gear", 3.0)
        ]
    );
}

#[test]
fn signals_of_any_place_and_length() {
    let data = [0x81, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x88];
    assert_eq!(single("0|1@1+ (1,0)", &data), Some(1.0));
    assert_eq!(single("7|1@0- (1,0)", &data), Some(-1.0));
    assert_eq!(single("63|1@1- (1,0)", &data), Some(-1.0));
    assert_eq!(single("7|3@1+ (1,0)", &data), Some(5.0));
    assert_eq!(single("0|9@0+ (1,0)", &data), Some(258.0));
    let whole = |order| {
        let db = parse(&format!(
            "BO_ 1 M: 8 A\n SG_ S : {order} (1,0) [0|0] \"\" A\n"
        ));
        decode(&db, &standard(1, &data))[0].1.unwrap().raw
    };
    assert_eq!(whole("0|64@1+"), RawValue::Integer(0x8807_0605_0403_0281));
    assert_eq!(whole("7|64@0+"), RawValue::Integer(0x8102_0304_0506_0788));
    assert_eq!(
        whole("0|64@1-"),
        RawValue::Integer(0x8807_0605_0403_0281 - (1 << 64))
    );
}

#[test]
fn float_signals() {
    let db = parse(DEMO);
    let mut data = [1, 0, 0, 0, 0, 0, 0, 7];
    data[1..5].copy_from_slice(&12.5_f32.to_le_bytes());
    assert_eq!(
        physical(&db, &standard(0x300, &data)),
        [("Page", 1.0), ("FuelRate", 12.5), ("Counter", 7.0)]
    );
    let position = extended(0x18FE_F1FE, &48.8566_f64.to_le_bytes());
    assert_eq!(physical(&db, &position), [("Latitude", 48.8566)]);
}

#[test]
fn only_the_selected_signals_are_present() {
    let db = parse(DEMO);
    let names = |page| -> Vec<&str> {
        let frame = standard(0x300, &[page, 0, 0, 0, 0, 0, 0, 0]);
        decode(&db, &frame).into_iter().map(|(n, _)| n).collect()
    };
    assert_eq!(names(0), ["Page", "OilPressure", "Spare", "Counter"]);
    assert_eq!(names(2), ["Page", "Spare", "Counter"]);
    assert_eq!(names(9), ["Page", "Counter"]);
}

#[test]
fn extended_multiplexing() {
    let db = parse(EXTENDED_MUX);
    let names = |service, item| -> Vec<&str> {
        let frame = standard(0x400, &[service, item, 0, 0, 0, 0, 0, 0]);
        decode(&db, &frame).into_iter().map(|(n, _)| n).collect()
    };
    assert_eq!(names(1, 12), ["Service", "Item", "Voltage"]);
    assert_eq!(names(1, 3), ["Service", "Item", "Current"]);
    assert_eq!(names(6, 3), ["Service", "Raw"]);
    // Byte 1 holds 3, but it is not "Item" here.
    assert_eq!(names(0, 3), ["Service"]);
}

#[test]
fn what_cannot_be_read_has_no_value() {
    let db = parse(DEMO);
    let short = decode(&db, &standard(0x100, &[0x40, 0x1F, 0x5A]));
    let known: Vec<_> = short.iter().map(|(n, v)| (*n, v.is_some())).collect();
    assert_eq!(
        known,
        [
            ("EngineSpeed", true),
            ("CoolantTemp", true),
            ("Torque", false),
            ("EngineState", false),
        ]
    );
    // Without the multiplexor, nothing tells which signals are there.
    let empty = decode(&db, &standard(0x300, &[]));
    assert_eq!(empty, [("Page", None), ("Counter", None)]);
    // Too long for the declared message, although the frame has the bits.
    let db = parse("BO_ 1 M: 1 A\n SG_ S : 0|16@1+ (1,0) [0|0] \"\" A\n");
    assert_eq!(decode(&db, &standard(1, &[1, 2])), [("S", None)]);
}

#[test]
fn remote_and_error_frames() {
    let db = parse(&format!("{DEMO}BO_ 0 Zero: 8 A\n"));
    let remote = CanFrame::remote(CanId::standard(0x100).unwrap(), 8).unwrap();
    assert_eq!(decode(&db, &remote), []);
    assert_eq!(name_for(&db, &standard(0, &[])), Some("Zero"));
    assert_eq!(name_for(&db, &CanFrame::error(0)), None);
}

#[test]
fn identifiers_match_with_their_format() {
    let db = parse(DEMO);
    assert_eq!(name_for(&db, &standard(0x100, &[])), Some("EngineData"));
    assert_eq!(name_for(&db, &extended(0x100, &[])), None);
    // Not J1939: another source address is another message.
    assert_eq!(name_for(&db, &extended(0x18FE_F1FE, &[])), Some("Position"));
    assert_eq!(name_for(&db, &extended(0x18FE_F100, &[])), None);
}

#[test]
fn j1939_identifiers_match_on_the_pgn() {
    // 2147483648 + 0x18EA00FE: a request, whose third byte is the destination address.
    let db = parse(&format!(
        "{J1939}BO_ 2565472510 Request: 3 Engine\n\nBO_ 2364539904 FromZero: 8 Engine\n"
    ));
    // Any priority and source address.
    assert_eq!(name_for(&db, &extended(0x0CF0_0427, &[])), Some("EEC1"));
    assert_eq!(name_for(&db, &extended(0x18F0_0403, &[])), Some("EEC1"));
    assert_eq!(name_for(&db, &extended(0x0CF0_0500, &[])), None);
    // The exact identifier is preferred.
    let exact = 2_364_539_904_u32 & 0x1FFF_FFFF;
    assert_eq!(name_for(&db, &extended(exact, &[])), Some("FromZero"));
    // Any destination address.
    assert_eq!(name_for(&db, &extended(0x18EA_2103, &[])), Some("Request"));
}
