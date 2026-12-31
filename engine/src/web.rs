//! The browser's way in. Listens on this machine only.
use crate::api::Engine;
use crate::store::Result;
use std::collections::{HashSet, VecDeque};
use std::io::Read;
use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex};
use tiny_http::{Header, Method, Request, Response, Server};

#[derive(rust_embed::RustEmbed)]
#[folder = "../ui/dist"]
struct Screens;

const MAX_BODY: u64 = 64 * 1024;
const CSP: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'none'";

pub struct Web {
    pub port: u16,
    engine: Arc<Engine>,
    links: Mutex<HashSet<String>>,
    sessions: Mutex<VecDeque<String>>,
}

fn secret() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn start(engine: Arc<Engine>, port: u16) -> Result<Arc<Web>> {
    let server = Server::http((Ipv4Addr::LOCALHOST, port)).map_err(|e| e.to_string())?;
    let port = server.server_addr().to_ip().ok_or("No web address")?.port();
    let web = Arc::new(Web { port, engine, links: Mutex::default(), sessions: Mutex::default() });
    let serving = web.clone();
    std::thread::spawn(move || {
        for request in server.incoming_requests() {
            serving.answer(request);
        }
    });
    Ok(web)
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("header is plain text")
}

type Reply = Response<std::io::Cursor<Vec<u8>>>;

fn plain(status: u16, message: &str) -> Reply { Response::from_string(message).with_status_code(status) }

impl Web {
    /// A link that signs one browser in, once.
    pub fn link(&self) -> Result<String> {
        if !self.engine.web_access() { return Err("Opening in a web browser is switched off".into()); }
        let token = secret()?;
        let mut links = self.links.lock().unwrap();
        if links.len() >= 16 { links.clear(); }
        links.insert(token.clone());
        Ok(format!("http://127.0.0.1:{}/auth?t={token}", self.port))
    }

    fn answer(&self, mut request: Request) {
        let reply = self.route(&mut request);
        let _ = request.respond(
            reply.with_header(header("Content-Security-Policy", CSP))
                .with_header(header("X-Content-Type-Options", "nosniff"))
                .with_header(header("Referrer-Policy", "no-referrer"))
                .with_header(header("Cache-Control", "no-store")),
        );
    }

    fn route(&self, request: &mut Request) -> Reply {
        let value = |name: &'static str| request.headers().iter().find(|h| h.field.equiv(name)).map(|h| h.value.as_str().to_string());
        let (host, origin, cookie) = (value("Host").unwrap_or_default(), value("Origin"), value("Cookie").unwrap_or_default());
        // refuse other names for this address, so a website cannot reach us by re-pointing its domain
        if host != format!("127.0.0.1:{}", self.port) && host != format!("localhost:{}", self.port) {
            return plain(403, "Wrong address");
        }
        if !self.engine.web_access() { return plain(403, "Opening in a web browser is switched off"); }
        let url = request.url().to_string();

        if let Some(method) = url.strip_prefix("/api/") {
            if *request.method() != Method::Post { return plain(405, "Use POST"); }
            if origin.as_deref() != Some(&format!("http://{host}")) { return plain(403, "Wrong origin"); }
            let name = format!("guard{}=", self.port);
            let signed_in = cookie.split(';').filter_map(|c| c.trim().strip_prefix(&name))
                .any(|s| self.sessions.lock().unwrap().iter().any(|known| known == s));
            if !signed_in { return plain(401, "Open Dhurta Guard in this browser from the app window"); }
            let mut body = String::new();
            if request.as_reader().take(MAX_BODY).read_to_string(&mut body).is_err() { return plain(400, "Bad request"); }
            let params = if body.is_empty() { serde_json::json!({}) } else {
                match serde_json::from_str(&body) { Ok(p) => p, Err(_) => return plain(400, "Bad request") }
            };
            let (status, result) = match self.engine.dispatch(method, &params, now_ms()) {
                Ok(v) => (200, serde_json::json!({ "ok": v })),
                Err(e) => (400, serde_json::json!({ "error": e })),
            };
            return plain(status, &result.to_string()).with_header(header("Content-Type", "application/json"));
        }

        if let Some(token) = url.strip_prefix("/auth?t=") {
            if !self.links.lock().unwrap().remove(token) { return plain(403, "That link has been used or has expired"); }
            let Ok(session) = secret() else { return plain(500, "Could not sign in") };
            let mut sessions = self.sessions.lock().unwrap();
            sessions.push_back(session.clone());
            if sessions.len() > 8 { sessions.pop_front(); }
            return plain(302, "")
                .with_header(header("Location", "/"))
                .with_header(header("Set-Cookie", &format!("guard{}={session}; Path=/; HttpOnly; SameSite=Strict", self.port)));
        }

        let path = url.split(['?', '#']).next().unwrap_or("").trim_start_matches('/');
        let path = if path.is_empty() { "index.html" } else { path };
        let Some(file) = Screens::get(path) else { return plain(404, "Not found") };
        let kind = match path.rsplit('.').next() {
            Some("html") => "text/html; charset=utf-8",
            Some("js") => "text/javascript",
            Some("css") => "text/css",
            Some("json") => "application/json",
            Some("svg") => "image/svg+xml",
            _ => "application/octet-stream",
        };
        let mut data = file.data.into_owned();
        if path == "index.html" {
            data = String::from_utf8_lossy(&data).replacen("<head>", "<head><meta name=\"guard-engine\" content=\"1\">", 1).into_bytes();
        }
        Response::from_data(data).with_header(header("Content-Type", kind))
    }
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}
