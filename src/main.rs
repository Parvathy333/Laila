#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod app;
mod audio;
mod bubble;
mod canvas;
mod character;
mod clock;
mod config;
mod dev;
mod http;
mod input;
mod json;
mod memory;
mod persona;
mod secrets;
mod tts;
mod vision;
mod web;
mod win32;

fn main() {
    // Enable Per-Monitor V2 DPI awareness before any window is created.
    win32::enable_per_monitor_dpi_v2();

    // Prevent duplicate instances of Laila.
    let _instance_guard = match win32::SingleInstanceGuard::acquire("Local\\com.parvathy.laila.companion") {
        Some(g) => g,
        None => return,
    };

    let mut app = app::LailaApp::new().expect("failed to initialize Laila window");
    app.run();
}
