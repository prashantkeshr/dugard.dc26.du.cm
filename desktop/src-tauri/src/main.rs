// No console window behind the app in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod engine;
mod instance;
mod startup;
mod tray;

fn main() {
    let Some(asked) = instance::claim() else { return };
    // started by Windows at sign-in: stay in the tray
    let hidden = std::env::args().any(|a| a == "--tray");
    let asked = asked as usize;
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![engine::guard])
        .setup(move |app| {
            tray::setup(app)?;
            let handle = app.handle().clone();
            instance::on_asked(asked as _, move || tray::show(&handle));
            if !hidden { tray::show(app.handle()); }
            Ok(())
        })
        // closing the window leaves the tray icon; Quit is in its menu
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("Dhurta Guard could not start");
}
