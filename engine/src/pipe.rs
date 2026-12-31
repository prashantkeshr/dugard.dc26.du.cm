//! The native window's way in: a named pipe only the signed-in user can open.
use crate::api::Engine;
use crate::store::Result;
use crate::secure::{current_user_sid, Descriptor};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;

pub const PIPE: &str = r"\\.\pipe\dhurta-guard";
const MAX_LINE: u64 = 64 * 1024;
/// Read and write data, without the right to create another instance of the pipe.
pub const CLIENT_RIGHTS: u32 = 0x12019B;

/// Full control for SYSTEM and Administrators. An elevated engine gives the user only
/// client rights; an unelevated one runs as the user, who then needs to own the pipe.
pub fn descriptor(user: &str, elevated: bool) -> String {
    let rights = if elevated { format!("0x{CLIENT_RIGHTS:x}") } else { "GA".to_string() };
    format!("D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;{rights};;;{user})")
}

fn create(name: &str, user: &str, first: bool) -> Result<NamedPipeServer> {
    let rules = Descriptor::new(&descriptor(user, crate::etw::is_elevated()))?;
    let mut attributes = rules.attributes();
    unsafe {
        ServerOptions::new()
            .first_pipe_instance(first)
            .reject_remote_clients(true)
            .create_with_security_attributes_raw(name, (&mut attributes as *mut SECURITY_ATTRIBUTES).cast())
    }
    .map_err(|e| format!("Cannot open the pipe (is the engine already running?): {e}"))
}

/// Fails if anything already owns the name.
pub fn bind(name: &str) -> Result<NamedPipeServer> { bind_for(name, &current_user_sid()?) }
pub fn bind_for(name: &str, user: &str) -> Result<NamedPipeServer> { create(name, user, true) }

pub async fn serve(engine: Arc<Engine>, name: String, server: NamedPipeServer) {
    match current_user_sid() {
        Ok(user) => serve_for(engine, name, user, server).await,
        Err(e) => eprintln!("{e}"),
    }
}

pub async fn serve_for(engine: Arc<Engine>, name: String, user: String, mut server: NamedPipeServer) {
    loop {
        if server.connect().await.is_err() {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            continue;
        }
        let next = loop {
            match create(&name, &user, false) {
                Ok(next) => break next,
                Err(e) => { eprintln!("{e}"); tokio::time::sleep(std::time::Duration::from_secs(1)).await; }
            }
        };
        let client = std::mem::replace(&mut server, next);
        tokio::spawn(talk(engine.clone(), client));
    }
}

async fn talk(engine: Arc<Engine>, client: NamedPipeServer) {
    let mut client = BufReader::new(client);
    loop {
        let mut line = String::new();
        match (&mut client).take(MAX_LINE).read_line(&mut line).await {
            Ok(n) if n > 0 && line.ends_with('\n') => {}
            _ => return,
        }
        let answer = match serde_json::from_str::<serde_json::Value>(&line) {
            Ok(request) => {
                // some requests change Windows' settings and take seconds
                let engine = engine.clone();
                let done = tokio::task::spawn_blocking(move || {
                    engine.dispatch(request["method"].as_str().unwrap_or(""), &request["params"], crate::web::now_ms())
                }).await;
                match done.unwrap_or_else(|_| Err("The engine could not finish that".into())) {
                    Ok(v) => serde_json::json!({ "ok": v }),
                    Err(e) => serde_json::json!({ "error": e }),
                }
            }
            Err(_) => serde_json::json!({ "error": "Bad request" }),
        };
        if client.write_all(format!("{answer}\n").as_bytes()).await.is_err() { return; }
    }
}
