// No console window behind the app in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod engine;

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![engine::guard])
        .run(tauri::generate_context!())
        .expect("Dhurta Guard could not start");
}
