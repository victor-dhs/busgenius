//! Tauri adapter of Busgenius: exposes the engine to the React UI (ADR-005).

mod commands;
mod databases;
mod state;

use tauri::Manager;

/// Builds and runs the desktop application.
///
/// # Panics
///
/// Panics if the Tauri application cannot be built.
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state::AppState::new())
        .invoke_handler(tauri::generate_handler![
            commands::list_interfaces,
            commands::connect,
            commands::disconnect,
            commands::session_status,
            commands::trace_tail,
            commands::trace_window,
            commands::fixed_view,
            commands::set_filter,
            databases::pick_databases,
            databases::open_databases,
            databases::remove_database,
            databases::find_messages,
            databases::message_details
        ])
        .build(tauri::generate_context!())
        .expect("error while building the Busgenius application")
        .run(|app, event| {
            // Tauri exits the process without dropping managed state: stop the engine
            // threads explicitly so drivers are closed cleanly.
            if matches!(event, tauri::RunEvent::Exit) {
                app.state::<state::AppState>().close_session();
            }
        });
}
