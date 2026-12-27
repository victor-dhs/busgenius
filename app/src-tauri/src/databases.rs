//! Commands about the DBC files in use.

use std::path::{Path, PathBuf};

use busgenius_dbc::{DatabaseFile, DatabaseSet, Message};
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
