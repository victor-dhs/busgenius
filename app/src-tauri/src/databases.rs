//! Commands about the DBC files in use.

use std::path::{Path, PathBuf};

use busgenius_dbc::{ByteOrder, DatabaseFile, DatabaseSet, IdMatch, Message, Signal, ValueType};
use busgenius_engine::id_text;
use serde::Serialize;
use tauri::{State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

use crate::commands::lock;
use crate::state::AppState;

/// One DBC file.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseDto {
    path: String,
    name: String,
    /// Why the file gives nothing, if so.
    error: Option<String>,
    messages: usize,
    signals: usize,
    warnings: Vec<String>,
}

/// A message hidden by the one of another file.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictDto {
    id: String,
    used: String,
    used_file: String,
    hidden: String,
    hidden_file: String,
}

/// Every DBC file in use; answer of the commands that change them.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabasesDto {
    databases: Vec<DatabaseDto>,
    conflicts: Vec<ConflictDto>,
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn database_dto(file: &DatabaseFile) -> DatabaseDto {
    let (error, database) = match &file.content {
        Ok(database) => (None, Some(database)),
        Err(error) => (Some(error.to_string()), None),
    };
    let messages: &[Message] = database.map_or(&[], |d| &d.messages);
    DatabaseDto {
        path: file.path.to_string_lossy().into_owned(),
        name: file_name(&file.path),
        error,
        messages: messages.len(),
        signals: messages.iter().map(|m| m.signals.len()).sum(),
        warnings: database.map_or_else(Vec::new, |d| {
            d.warnings.iter().map(ToString::to_string).collect()
        }),
    }
}

fn databases_dto(set: &DatabaseSet) -> DatabasesDto {
    DatabasesDto {
        databases: set.files().iter().map(database_dto).collect(),
        conflicts: set
            .conflicts()
            .into_iter()
            .map(|conflict| ConflictDto {
                id: id_text(conflict.hidden.1.id),
                used: conflict.used.1.name.clone(),
                used_file: file_name(conflict.used.0),
                hidden: conflict.hidden.1.name.clone(),
                hidden_file: file_name(conflict.hidden.0),
            })
            .collect(),
    }
}

/// Asks the user for DBC files; empty when they cancel.
#[tauri::command(async)]
pub fn pick_databases(window: WebviewWindow) -> Vec<String> {
    window
        .dialog()
        .file()
        .set_parent(&window)
        .add_filter("DBC", &["dbc"])
        .blocking_pick_files()
        .unwrap_or_default()
        .into_iter()
        .map(|path| path.to_string())
        .collect()
}

/// Reads the files at `paths` and adds them; one already in use is read again.
#[tauri::command(async)]
pub fn open_databases(state: State<'_, AppState>, paths: Vec<PathBuf>) -> DatabasesDto {
    // Read before locking: a file can be slow to reach, on a network drive for instance.
    let files: Vec<_> = paths.into_iter().map(DatabaseFile::read).collect();
    let mut set = lock(&state.databases);
    for file in files {
        set.insert(file);
    }
    databases_dto(&set)
}

/// Stops using the file at `path`.
#[tauri::command(async)]
pub fn remove_database(state: State<'_, AppState>, path: PathBuf) -> DatabasesDto {
    let mut set = lock(&state.databases);
    set.remove(&path);
    databases_dto(&set)
}

/// A message in the list of the DBC panel.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageDto {
    path: String,
    index: usize,
    id: String,
    name: String,
    length: u64,
    signals: usize,
    /// Names of the signals that made the search find the message.
    matches: Vec<String>,
}

/// Answer of `find_messages`.
#[derive(Debug, Serialize)]
pub struct MessagesDto {
    total: usize,
    messages: Vec<MessageDto>,
}

/// The first `limit` messages that match `query`, and how many there are in all.
#[tauri::command(async)]
pub fn find_messages(state: State<'_, AppState>, query: String, limit: usize) -> MessagesDto {
    let set = lock(&state.databases);
    let found = set.search(&query);
    MessagesDto {
        total: found.len(),
        messages: found
            .into_iter()
            .take(limit)
            .map(|found| MessageDto {
                path: found.path.to_string_lossy().into_owned(),
                index: found.index,
                id: id_text(found.message.id),
                name: found.message.name.clone(),
                length: found.message.length,
                signals: found.message.signals.len(),
                matches: found.signals.iter().map(|s| s.name.clone()).collect(),
            })
            .collect(),
    }
}

/// What a message says and holds.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageDetailsDto {
    comment: Option<String>,
    transmitter: Option<String>,
    cycle_time_ms: Option<u32>,
    j1939: bool,
    signals: Vec<SignalDto>,
}

/// Text of a raw value, which is a string since JSON numbers cannot hold every one.
#[derive(Debug, Serialize)]
pub struct LabelDto {
    raw: String,
    text: String,
}

/// When a multiplexed signal is there: position of its multiplexor among the signals, and the
/// accepted values, as (first, last).
#[derive(Debug, Serialize)]
pub struct MultiplexedDto {
    multiplexor: usize,
    values: Vec<(u64, u64)>,
}

/// A signal.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignalDto {
    name: String,
    comment: Option<String>,
    multiplexed: Option<MultiplexedDto>,
    start_bit: u64,
    length: u64,
    byte_order: &'static str,
    value_type: &'static str,
    factor: f64,
    offset: f64,
    range: Option<(f64, f64)>,
    unit: String,
    labels: Vec<LabelDto>,
    decodable: bool,
}

fn signal_dto(signal: &Signal) -> SignalDto {
    SignalDto {
        name: signal.name.clone(),
        comment: signal.comment.clone(),
        multiplexed: signal.multiplexed.as_ref().map(|condition| MultiplexedDto {
            multiplexor: condition.multiplexor,
            values: condition
                .values
                .iter()
                .map(|v| (*v.start(), *v.end()))
                .collect(),
        }),
        start_bit: signal.start_bit,
        length: signal.length,
        byte_order: match signal.byte_order {
            ByteOrder::Intel => "Intel",
            ByteOrder::Motorola => "Motorola",
        },
        value_type: match signal.value_type {
            ValueType::Unsigned => "unsigned",
            ValueType::Signed => "signed",
            ValueType::Float32 => "float",
            ValueType::Float64 => "double",
        },
        factor: signal.factor,
        offset: signal.offset,
        range: signal.range,
        unit: signal.unit.clone(),
        labels: signal
            .labels
            .iter()
            .map(|label| LabelDto {
                raw: label.raw.to_string(),
                text: label.text.clone(),
            })
            .collect(),
        decodable: signal.decodable,
    }
}

/// The message at `index` in the file at `path`; `None` if it is no longer there.
#[tauri::command(async)]
pub fn message_details(
    state: State<'_, AppState>,
    path: PathBuf,
    index: usize,
) -> Option<MessageDetailsDto> {
    let set = lock(&state.databases);
    let file = set.files().iter().find(|f| f.path == path)?;
    let message = file.content.as_ref().ok()?.messages.get(index)?;
    Some(MessageDetailsDto {
        comment: message.comment.clone(),
        transmitter: message.transmitter.clone(),
        cycle_time_ms: message.cycle_time_ms,
        j1939: message.id_match == IdMatch::J1939Pgn,
        signals: message.signals.iter().map(signal_dto).collect(),
    })
}
