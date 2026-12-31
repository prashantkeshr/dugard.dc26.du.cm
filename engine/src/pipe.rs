//! The native window's way in: a named pipe only the signed-in user can open.
use crate::api::Engine;
use crate::store::Result;
use std::ffi::c_void;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, HANDLE};
use windows_sys::Win32::Security::Authorization::{ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW};
use windows_sys::Win32::Security::{GetTokenInformation, TokenUser, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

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

fn current_user_sid() -> Result<String> {
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 { return Err("Cannot read the user".into()); }
        let mut buffer = [0u64; 64];
        let mut used = 0;
        let read = GetTokenInformation(token, TokenUser, buffer.as_mut_ptr().cast(), size_of_val(&buffer) as u32, &mut used);
        CloseHandle(token);
        if read == 0 { return Err("Cannot read the user".into()); }
        let user = &*(buffer.as_ptr() as *const TOKEN_USER);
        let mut text: *mut u16 = std::ptr::null_mut();
        if ConvertSidToStringSidW(user.User.Sid, &mut text) == 0 { return Err("Cannot read the user".into()); }
        let length = (0..).take_while(|&i| *text.add(i) != 0).count();
        let sid = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
        LocalFree(text.cast());
        Ok(sid)
    }
}

fn create(name: &str, first: bool) -> Result<NamedPipeServer> {
    let sddl: Vec<u16> = descriptor(&current_user_sid()?, crate::etw::is_elevated()).encode_utf16().chain([0]).collect();
    unsafe {
        let mut descriptor: *mut c_void = std::ptr::null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), 1, &mut descriptor, std::ptr::null_mut()) == 0 {
            return Err("Cannot protect the pipe".into());
        }
        let mut attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor,
            bInheritHandle: 0,
        };
        let server = ServerOptions::new()
            .first_pipe_instance(first)
            .reject_remote_clients(true)
            .create_with_security_attributes_raw(name, (&mut attributes as *mut SECURITY_ATTRIBUTES).cast());
        LocalFree(descriptor);
        server.map_err(|e| format!("Cannot open the pipe (is the engine already running?): {e}"))
    }
}

/// Fails if anything already owns the name.
pub fn bind(name: &str) -> Result<NamedPipeServer> { create(name, true) }

pub async fn serve(engine: Arc<Engine>, name: String, mut server: NamedPipeServer) {
    loop {
        if server.connect().await.is_err() {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            continue;
        }
        let next = match create(&name, false) {
            Ok(next) => next,
            Err(e) => { eprintln!("{e}"); return; }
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
                let method = request["method"].as_str().unwrap_or("");
                match engine.dispatch(method, &request["params"], crate::web::now_ms()) {
                    Ok(v) => serde_json::json!({ "ok": v }),
                    Err(e) => serde_json::json!({ "error": e }),
                }
            }
            Err(_) => serde_json::json!({ "error": "Bad request" }),
        };
        if client.write_all(format!("{answer}\n").as_bytes()).await.is_err() { return; }
    }
}
