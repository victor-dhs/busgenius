//! Shared state of the application, managed by Tauri.

use std::sync::{Arc, Mutex};

use busgenius_dbc::DatabaseSet;
use busgenius_engine::{DEFAULT_TRACE_CAPACITY, LiveSession, TraceStore};

/// State shared by every command.
///
/// Lock discipline: never hold `trace` while closing or dropping a session, and never
/// hold `session` while opening one.
pub struct AppState {
    /// Trace fed by the live session.
    pub trace: Arc<Mutex<TraceStore>>,
    /// Current live session, if connected.
    pub session: Mutex<Option<LiveSession>>,
    /// Interface names of the last session, kept after disconnecting.
    pub names: Mutex<Vec<String>>,
    /// DBC files in use.
    pub databases: Mutex<DatabaseSet>,
}

impl AppState {
    /// Creates the state with an empty trace and no session.
    #[must_use]
    pub fn new() -> Self {
        Self {
            trace: Arc::new(Mutex::new(TraceStore::new(DEFAULT_TRACE_CAPACITY))),
            session: Mutex::new(None),
            names: Mutex::new(Vec::new()),
            databases: Mutex::new(DatabaseSet::default()),
        }
    }

    /// Takes the session out of its mutex and closes it, without holding any lock.
    pub fn close_session(&self) {
        let session = self
            .session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let Some(session) = session {
            session.close();
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}
