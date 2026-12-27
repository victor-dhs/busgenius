//! Several DBC files used together.

use std::fs;
use std::path::{Path, PathBuf};

use crate::{Database, DbcError, Message};

/// Why a file gives no database.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// The file could not be opened.
    #[error("cannot open the file: {0}")]
    Io(#[from] std::io::Error),
    /// The file was opened but is not a DBC.
    #[error(transparent)]
    Dbc(#[from] DbcError),
}

/// A file and what was read from it.
#[derive(Debug)]
pub struct DatabaseFile {
    /// Where the file is.
    pub path: PathBuf,
    /// Its content, or why there is none.
    pub content: Result<Database, LoadError>,
}

impl DatabaseFile {
    /// Reads the file at `path`.
    #[must_use]
    pub fn read(path: PathBuf) -> Self {
        let content = fs::read(&path)
            .map_err(LoadError::from)
            .and_then(|bytes| Ok(Database::parse(&bytes)?));
        Self { path, content }
    }
}

/// The files in use, in the order they were added. When several of them know an identifier,
/// the first one is used.
#[derive(Debug, Default)]
pub struct DatabaseSet {
    files: Vec<DatabaseFile>,
}

/// A message that is never used, because a file before its own knows the identifier and
/// describes it differently.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Conflict<'a> {
    /// File and message that are used.
    pub used: (&'a Path, &'a Message),
    /// File and message that are not.
    pub hidden: (&'a Path, &'a Message),
}

impl DatabaseSet {
    /// The files, including those that could not be read.
    #[must_use]
    pub fn files(&self) -> &[DatabaseFile] {
        &self.files
    }

    /// Adds a file at the end, or puts it in place of the one that has the same path.
    pub fn insert(&mut self, file: DatabaseFile) {
        match self.files.iter_mut().find(|f| f.path == file.path) {
            Some(existing) => *existing = file,
            None => self.files.push(file),
        }
    }

    /// Removes the file at `path`, if there.
    pub fn remove(&mut self, path: &Path) {
        self.files.retain(|f| f.path != path);
    }

    /// The messages hidden by another file. Files that describe a message the same way, such
    /// as two versions of one database, are not in conflict about it.
    #[must_use]
    pub fn conflicts(&self) -> Vec<Conflict<'_>> {
        let databases: Vec<_> = self
            .files
            .iter()
            .filter_map(|f| Some((f.path.as_path(), f.content.as_ref().ok()?)))
            .collect();
        let mut conflicts = Vec::new();
        for (position, (path, database)) in databases.iter().enumerate() {
            for message in &database.messages {
                let used = databases[..position]
                    .iter()
                    .find_map(|(path, earlier)| Some((*path, earlier.message_by_id(message.id)?)));
                if let Some(used) = used.filter(|(_, used)| *used != message) {
                    conflicts.push(Conflict {
                        used,
                        hidden: (path, message),
                    });
                }
            }
        }
        conflicts
    }
}
