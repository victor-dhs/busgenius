//! Tests for `DatabaseFile` and `DatabaseSet`.

use std::fs;
use std::path::PathBuf;

use busgenius_dbc::{DatabaseFile, DatabaseSet, DbcError, LoadError};
use tempfile::TempDir;

/// Writes `body` in a file and reads it as a DBC.
fn file(dir: &TempDir, name: &str, body: &str) -> DatabaseFile {
    let path = dir.path().join(name);
    fs::write(&path, body).unwrap();
    DatabaseFile::read(path)
}

fn set(files: impl IntoIterator<Item = DatabaseFile>) -> DatabaseSet {
    let mut set = DatabaseSet::default();
    for file in files {
        set.insert(file);
    }
    set
}

fn names(set: &DatabaseSet) -> Vec<String> {
    set.files()
        .iter()
        .map(|f| f.path.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

/// Names of the used and hidden messages.
fn conflicts(set: &DatabaseSet) -> Vec<(&str, &str)> {
    set.conflicts()
        .iter()
        .map(|c| (c.used.1.name.as_str(), c.hidden.1.name.as_str()))
        .collect()
}

#[test]
fn a_file_that_cannot_be_used_says_why() {
    let dir = TempDir::new().unwrap();
    let missing = DatabaseFile::read(dir.path().join("missing.dbc"));
    assert!(matches!(missing.content, Err(LoadError::Io(_))));

    let text = file(&dir, "notes.dbc", "nothing to see here");
    assert!(matches!(
        text.content,
        Err(LoadError::Dbc(DbcError::NotDbc))
    ));

    // They stay listed, and do not disturb the others.
    let good = file(&dir, "good.dbc", "BO_ 1 A: 8 X\n");
    let set = set([missing, text, good]);
    assert_eq!(names(&set), ["missing.dbc", "notes.dbc", "good.dbc"]);
    assert_eq!(set.conflicts(), []);
}

#[test]
fn a_file_read_again_keeps_its_place() {
    let dir = TempDir::new().unwrap();
    let mut set = set([
        file(&dir, "a.dbc", "BO_ 1 A: 8 X\n"),
        file(&dir, "b.dbc", "BO_ 2 B: 8 X\n"),
    ]);
    set.insert(file(&dir, "a.dbc", "BO_ 1 New: 8 X\n"));
    assert_eq!(names(&set), ["a.dbc", "b.dbc"]);
    let content = set.files()[0].content.as_ref().unwrap();
    assert_eq!(content.messages[0].name, "New");

    set.remove(&dir.path().join("a.dbc"));
    set.remove(&PathBuf::from("unknown.dbc"));
    assert_eq!(names(&set), ["b.dbc"]);
}

#[test]
fn the_first_file_wins_and_the_difference_is_reported() {
    let dir = TempDir::new().unwrap();
    let set = set([
        file(&dir, "a.dbc", "BO_ 1 Same: 8 X\nBO_ 2 Mine: 8 X\n"),
        // 2147483650 is 2 in extended format: another identifier.
        file(
            &dir,
            "b.dbc",
            "BO_ 1 Same: 8 X\nBO_ 2 Yours: 8 X\nBO_ 2147483650 Other: 8 X\n",
        ),
        file(&dir, "c.dbc", "BO_ 2 Theirs: 8 X\n"),
    ]);
    assert_eq!(conflicts(&set), [("Mine", "Yours"), ("Mine", "Theirs")]);
}

#[test]
fn j1939_messages_conflict_on_their_pgn() {
    let dir = TempDir::new().unwrap();
    let j1939 = "BA_DEF_ BO_ \"VFrameFormat\" ENUM \"StandardCAN\",\"ExtendedCAN\",\"reserved\",\"J1939PG\";\n\
                 BA_DEF_DEF_ \"VFrameFormat\" \"J1939PG\";\n";
    // Same PGN F004, from source addresses 00 and 01.
    let set = set([
        file(&dir, "a.dbc", &format!("BO_ 2364539904 Eec1: 8 X\n{j1939}")),
        file(&dir, "b.dbc", &format!("BO_ 2364539905 Copy: 8 X\n{j1939}")),
    ]);
    assert_eq!(conflicts(&set), [("Eec1", "Copy")]);
}

/// Names of the messages found, each with the signals that matched.
fn search<'a>(set: &'a DatabaseSet, query: &str) -> Vec<(&'a str, Vec<&'a str>)> {
    set.search(query)
        .into_iter()
        .map(|found| {
            let signals = found.signals.iter().map(|s| s.name.as_str()).collect();
            (found.message.name.as_str(), signals)
        })
        .collect()
}

#[test]
fn search_looks_at_messages_and_signals() {
    let dir = TempDir::new().unwrap();
    let set = set([
        DatabaseFile::read(dir.path().join("missing.dbc")),
        file(
            &dir,
            "a.dbc",
            "BO_ 256 Engine: 8 X\n SG_ Speed : 0|16@1+ (1,0) [0|0] \"\" X\n \
             SG_ Torque : 16|16@1+ (1,0) [0|0] \"\" X\n\
             BO_ 2364539904 Gearbox: 8 X\n SG_ OutputSpeed : 0|16@1+ (1,0) [0|0] \"\" X\n\
             CM_ BO_ 256 \"Sent by the ECU\";\nCM_ SG_ 256 Torque \"Couple réel\";\n",
        ),
        file(&dir, "b.dbc", "BO_ 1 Speedometer: 8 X\n"),
    ]);
    assert_eq!(search(&set, " ").len(), 3);
    assert_eq!(
        search(&set, "speed"),
        [
            ("Engine", vec!["Speed"]),
            ("Gearbox", vec!["OutputSpeed"]),
            ("Speedometer", vec![]),
        ]
    );
    // Every word counts, wherever it is.
    assert_eq!(search(&set, "SPEED engine"), [("Engine", vec!["Speed"])]);
    assert_eq!(
        search(&set, "speed torque"),
        [("Engine", vec!["Speed", "Torque"])]
    );
    assert_eq!(search(&set, "speed nothing"), []);
    // Comments and identifiers.
    assert_eq!(search(&set, "ecu"), [("Engine", vec![])]);
    assert_eq!(search(&set, "RÉEL"), [("Engine", vec!["Torque"])]);
    assert_eq!(search(&set, "0x100"), [("Engine", vec![])]);
    assert_eq!(search(&set, "0CF004"), [("Gearbox", vec![])]);
    assert_eq!(set.search("speedometer")[0].index, 0);
}
