//! Passes the screens' requests to the engine over its named pipe.
use crate::startup;
use serde_json::{json, Value};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::time::Duration;

const PIPE: &str = r"\\.\pipe\dhurta-guard";
// read and write data only, which is all the engine grants; must match engine/src/pipe.rs
const RIGHTS: u32 = 0x12019B;
const NOT_RUNNING: &str = "Dhurta Guard's engine is not running";

fn connect() -> Result<File, String> {
    for _ in 0..50 {
        // SECURITY_IDENTIFICATION: whoever owns the pipe may not act as this user
        match OpenOptions::new().access_mode(RIGHTS).security_qos_flags(0x0001_0000).open(PIPE) {
            Ok(file) => return Ok(file),
            // 231: every instance is busy for a moment
            Err(e) if e.raw_os_error() == Some(231) => std::thread::sleep(Duration::from_millis(10)),
            // 5: an engine is there but belongs to another Windows account
            Err(e) if e.raw_os_error() == Some(5) => return Err("Dhurta Guard's engine is running for another Windows account".into()),
            Err(_) => break,
        }
    }
    Err(NOT_RUNNING.into())
}

pub fn ask(method: &str, params: Value) -> Result<Value, String> {
    let mut pipe = connect()?;
    pipe.write_all(format!("{}\n", json!({ "method": method, "params": params })).as_bytes()).map_err(|_| NOT_RUNNING)?;
    let mut line = String::new();
    BufReader::new(pipe).read_line(&mut line).map_err(|_| NOT_RUNNING)?;
    let mut answer: Value = serde_json::from_str(&line).map_err(|_| NOT_RUNNING)?;
    match answer.get("error").and_then(Value::as_str) {
        Some(error) => Err(error.to_string()),
        None => Ok(answer["ok"].take()),
    }
}

#[tauri::command]
pub async fn guard(method: String, params: Value) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || answer(&method, params)).await.map_err(|e| e.to_string())?
}

/// "Start with Windows" belongs to this user's Windows settings, not to the engine.
fn answer(method: &str, params: Value) -> Result<Value, String> {
    if method == "updateSettings" {
        if let Some(on) = params["patch"]["startWithWindows"].as_bool() { startup::set(on)?; }
    }
    let mut result = ask(method, params)?;
    if method == "settings" { result["startWithWindows"] = json!(startup::enabled()); }
    Ok(result)
}
