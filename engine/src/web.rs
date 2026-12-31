//! The browser's way in. Listens on this machine only.
use crate::api::Engine;
use crate::store::Result;
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::{Bytes, Incoming};
use hyper::{header, Method, Request, Response};
use hyper_util::rt::{TokioIo, TokioTimer};
use std::collections::{HashSet, VecDeque};
use std::convert::Infallible;
use std::net::{Ipv4Addr, TcpListener};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Semaphore;

#[derive(rust_embed::RustEmbed)]
#[folder = "../ui/dist"]
struct Screens;

const MAX_BODY: usize = 64 * 1024;
const MAX_HEADERS: usize = 16 * 1024;
const MAX_CONNECTIONS: usize = 64;
/// No connection may stay longer than this, however slowly it reads or writes.
const PATIENCE: Duration = Duration::from_secs(20);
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
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(|e| e.to_string())?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let web = Arc::new(Web { port, engine, links: Mutex::default(), sessions: Mutex::default() });
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().map_err(|e| e.to_string())?;
    let serving = web.clone();
    std::thread::spawn(move || runtime.block_on(serving.accept(listener)));
    Ok(web)
}

type Reply = Response<Full<Bytes>>;

fn reply(status: u16, kind: &str, body: impl Into<Bytes>) -> Reply {
    Response::builder().status(status).header(header::CONTENT_TYPE, kind).body(Full::new(body.into())).expect("fixed headers")
}

fn plain(status: u16, message: &str) -> Reply { reply(status, "text/plain; charset=utf-8", message.to_string()) }

/// Every answer to the screens is JSON, refusals included.
fn refuse(status: u16, message: &str) -> Reply {
    reply(status, "application/json", serde_json::json!({ "error": message }).to_string())
}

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

    async fn accept(self: Arc<Self>, listener: TcpListener) {
        let Ok(listener) = tokio::net::TcpListener::from_std(listener) else { return };
        let room = Arc::new(Semaphore::new(MAX_CONNECTIONS));
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            };
            // when full, the newcomer is dropped rather than queued
            let Ok(seat) = room.clone().try_acquire_owned() else { continue };
            let web = self.clone();
            tokio::spawn(async move {
                let service = hyper::service::service_fn(move |request| {
                    let web = web.clone();
                    async move { Ok::<_, Infallible>(web.answer(request).await) }
                });
                let connection = hyper::server::conn::http1::Builder::new()
                    .timer(TokioTimer::new())
                    .header_read_timeout(Duration::from_secs(5))
                    .max_buf_size(MAX_HEADERS)
                    .serve_connection(TokioIo::new(stream), service);
                let _ = tokio::time::timeout(PATIENCE, connection).await;
                drop(seat);
            });
        }
    }

    async fn answer(&self, request: Request<Incoming>) -> Reply {
        let mut reply = self.route(request).await;
        for (name, value) in [
            (header::CONTENT_SECURITY_POLICY, CSP), (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::REFERRER_POLICY, "no-referrer"), (header::CACHE_CONTROL, "no-store"),
        ] {
            reply.headers_mut().insert(name, header::HeaderValue::from_static(value));
        }
        reply
    }

    async fn route(&self, request: Request<Incoming>) -> Reply {
        let value = |name: header::HeaderName| request.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
        let (host, origin, cookie) = (value(header::HOST).unwrap_or_default(), value(header::ORIGIN), value(header::COOKIE).unwrap_or_default());
        let url = request.uri().path_and_query().map(|p| p.as_str().to_string()).unwrap_or_default();
        let api = url.strip_prefix("/api/").map(str::to_string);
        let no = |status, message: &str| if api.is_some() { refuse(status, message) } else { plain(status, message) };
        // refuse other names for this address, so a website cannot reach us by re-pointing its domain
        if host != format!("127.0.0.1:{}", self.port) && host != format!("localhost:{}", self.port) {
            return no(403, "Wrong address");
        }
        if !self.engine.web_access() { return no(403, "Opening in a web browser is switched off"); }

        if let Some(method) = &api {
            if request.method() != Method::POST { return refuse(405, "Use POST"); }
            if origin.as_deref() != Some(&format!("http://{host}")) { return refuse(403, "Wrong origin"); }
            let name = format!("guard{}=", self.port);
            let signed_in = cookie.split(';').filter_map(|c| c.trim().strip_prefix(&name))
                .any(|s| self.sessions.lock().unwrap().iter().any(|known| known == s));
            if !signed_in { return refuse(401, "Open Dhurta Guard in this browser from the app window"); }
            let Ok(body) = Limited::new(request.into_body(), MAX_BODY).collect().await else { return refuse(400, "Bad request") };
            let body = body.to_bytes();
            let params = if body.is_empty() { serde_json::json!({}) } else {
                match serde_json::from_slice(&body) { Ok(p) => p, Err(_) => return refuse(400, "Bad request") }
            };
            let (engine, method) = (self.engine.clone(), method.clone());
            let done = tokio::task::spawn_blocking(move || engine.dispatch(&method, &params, now_ms())).await;
            return match done.unwrap_or_else(|_| Err("The engine could not finish that".into())) {
                Ok(v) => reply(200, "application/json", serde_json::json!({ "ok": v }).to_string()),
                Err(e) => refuse(400, &e),
            };
        }

        if let Some(token) = url.strip_prefix("/auth?t=") {
            if !self.links.lock().unwrap().remove(token) { return plain(403, "That link has been used or has expired"); }
            let Ok(session) = secret() else { return plain(500, "Could not sign in") };
            let mut sessions = self.sessions.lock().unwrap();
            sessions.push_back(session.clone());
            if sessions.len() > 8 { sessions.pop_front(); }
            let cookie = format!("guard{}={session}; Path=/; HttpOnly; SameSite=Strict", self.port);
            let mut signed = plain(302, "");
            signed.headers_mut().insert(header::LOCATION, header::HeaderValue::from_static("/"));
            if let Ok(value) = header::HeaderValue::from_str(&cookie) { signed.headers_mut().insert(header::SET_COOKIE, value); }
            return signed;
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
        reply(200, kind, data)
    }
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}
