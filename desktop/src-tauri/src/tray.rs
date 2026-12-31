//! The tray icon: current speed, pause, open and quit.
use crate::engine::ask;
use serde_json::{json, Value};
use std::time::Duration;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Manager};

pub fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn speed(bytes: f64) -> String {
    let (mut value, mut unit) = (bytes.max(0.0), 0);
    // 1023.95 would print as "1024.0", so move up a unit just before that
    while unit < 3 && value >= if unit == 0 { 1024.0 } else { 1023.95 } {
        value /= 1024.0;
        unit += 1;
    }
    let name = ["B", "KB", "MB", "GB"][unit];
    if unit == 0 { format!("{value:.0} {name}/s") } else { format!("{value:.1} {name}/s") }
}

fn tooltip(down: f64, up: f64, protection: &str) -> String {
    let state = if protection == "paused" { " (paused)" } else { "" };
    format!("Dhurta Guard{state}\nDown {}\nUp {}", speed(down), speed(up))
}

fn protection() -> String {
    ask("status", json!({})).ok().and_then(|s| s["protection"].as_str().map(String::from)).unwrap_or_else(|| "off".into())
}

pub fn setup(app: &App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Dhurta Guard", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", "Pause protection", false, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit (protection keeps running)", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &pause, &quit])?;
    let mut builder = TrayIconBuilder::new().tooltip("Dhurta Guard").menu(&menu).show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show(app),
            "pause" => { std::thread::spawn(|| ask("setProtection", json!({ "on": protection() == "paused" }))); }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event { show(tray.app_handle()); }
        });
    if let Some(icon) = app.default_window_icon() { builder = builder.icon(icon.clone()); }
    let tray = builder.build(app)?;

    std::thread::spawn(move || loop {
        let state = protection();
        let text = match ask("live", json!({})) {
            Ok(live) => {
                let number = |v: &Value| v.as_f64().unwrap_or(0.0);
                tooltip(number(&live["total"]["down"]), number(&live["total"]["up"]), &state)
            }
            Err(problem) => format!("Dhurta Guard\n{problem}"),
        };
        let _ = tray.set_tooltip(Some(text));
        let _ = pause.set_text(if state == "paused" { "Resume protection" } else { "Pause protection" });
        let _ = pause.set_enabled(state != "off");
        std::thread::sleep(Duration::from_secs(1));
    });
    Ok(())
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tooltip_shows_speed_and_whether_protection_is_paused() {
        assert_eq!(tooltip(1_572_864.0, 0.0, "on"), "Dhurta Guard\nDown 1.5 MB/s\nUp 0 B/s");
        assert_eq!(tooltip(2048.0, 500.0, "paused"), "Dhurta Guard (paused)\nDown 2.0 KB/s\nUp 500 B/s");
        assert_eq!(tooltip(1_048_570.0, 0.0, "off"), "Dhurta Guard\nDown 1.0 MB/s\nUp 0 B/s");
    }
}
