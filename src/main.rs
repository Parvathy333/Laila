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
mod jarvis;
mod json;
mod memory;
mod persona;
mod secrets;
mod tts;
mod vision;
mod web;
mod win32;

fn install_crash_logger() {
    std::panic::set_hook(Box::new(|info| {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let dir = std::path::PathBuf::from(appdata).join("Laila");
            let _ = std::fs::create_dir_all(&dir);
            let path = dir.join("crash.log");
            let location = info
                .location()
                .map(|l| format!("{}:{}", l.file(), l.line()))
                .unwrap_or_default();
            let msg = format!(
                "[{}] Panic in {} at {}\n",
                memory::now_unix(),
                std::thread::current().name().unwrap_or("worker"),
                location
            );
            let _ = std::fs::write(path, msg);
        }
    }));
}

fn main() {
    install_crash_logger();
    // Enable Per-Monitor V2 DPI awareness before any window is created.
    win32::enable_per_monitor_dpi_v2();

    // Prevent duplicate instances of Laila.
    let _instance_guard =
        match win32::SingleInstanceGuard::acquire("Local\\com.parvathy.laila.companion") {
            Some(g) => g,
            None => return,
        };

    let _apartment = win32::Apartment::init();
    let mut app = app::LailaApp::new().expect("failed to initialize Laila window");
    app.run();
}
