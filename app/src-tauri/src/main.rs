//! Busgenius desktop application entry point.

// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    busgenius_app_lib::run();
}
