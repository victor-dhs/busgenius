//! Tauri adapter of Busgenius: exposes the engine to the React UI (ADR-005).

mod demo;

use std::sync::Mutex;

use tauri::Manager;

/// Builds and runs the desktop application.
///
/// # Panics
///
/// Panics if the Tauri application cannot be built.
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            app.manage(Mutex::new(demo::DemoState::start()?));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            demo::get_stats,
            demo::start_generator,
            demo::stop_generator
        ])
        .build(tauri::generate_context!())
        .expect("error while building the Busgenius application")
        .run(|app, event| {
            // Tauri exits the process without dropping managed state: stop the engine
            // threads explicitly so drivers are closed cleanly.
            if matches!(event, tauri::RunEvent::Exit) {
                if let Ok(mut state) = app.state::<Mutex<demo::DemoState>>().lock() {
                    state.shutdown();
                }
            }
        });
}
