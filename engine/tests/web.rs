use guard_engine::api::Engine;
use guard_engine::store::Store;
use guard_engine::web;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;

fn start() -> (Arc<Engine>, Arc<web::Web>) {
    let engine = Arc::new(Engine::new(Store::memory().unwrap(), Box::new(|_| Default::default()), vec![]));
    let web = web::start(engine.clone(), 0).unwrap();
    (engine, web)
}

fn send(port: u16, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> (u16, String) {
    let mut request = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\nContent-Length: {}\r\n", body.len());
    if !headers.iter().any(|h| h.0 == "Host") { request += &format!("Host: 127.0.0.1:{port}\r\n"); }
    for (name, value) in headers { request += &format!("{name}: {value}\r\n"); }
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.write_all(format!("{request}\r\n{body}").as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    (answer.split(' ').nth(1).unwrap().parse().unwrap(), answer)
}

fn sign_in(web: &web::Web) -> String {
    let link = web.link().unwrap();
    let path = link.split_once(&web.port.to_string()).unwrap().1.to_string();
    let (status, answer) = send(web.port, "GET", &path, &[], "");
    assert_eq!(status, 302);
    assert_eq!(send(web.port, "GET", &path, &[], "").0, 403, "a link works once");
    let cookie = answer.lines().find(|l| l.to_lowercase().starts_with("set-cookie:")).unwrap();
    assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"));
    cookie.split_once(':').unwrap().1.split(';').next().unwrap().trim().to_string()
}

#[test]
fn api_needs_session_origin_and_host() {
    let (_, web) = start();
    let origin = format!("http://127.0.0.1:{}", web.port);
    let cookie = sign_in(&web);
    let ok = send(web.port, "POST", "/api/status", &[("Origin", &origin), ("Cookie", &cookie)], "{}");
    assert_eq!(ok.0, 200);
    assert!(ok.1.contains("\"source\":\"engine\""));
    assert_eq!(send(web.port, "POST", "/api/status", &[("Origin", &origin)], "{}").0, 401);
    assert_eq!(send(web.port, "POST", "/api/status", &[("Origin", &origin), ("Cookie", "guard=nope")], "{}").0, 401);
    assert_eq!(send(web.port, "POST", "/api/status", &[("Cookie", &cookie)], "{}").0, 403);
    assert_eq!(send(web.port, "POST", "/api/status", &[("Origin", "http://evil.example"), ("Cookie", &cookie)], "{}").0, 403);
    assert_eq!(send(web.port, "POST", "/api/status", &[("Host", "evil.example"), ("Origin", "http://evil.example"), ("Cookie", &cookie)], "{}").0, 403);
    let refused = send(web.port, "POST", "/api/setProtection", &[("Origin", &origin), ("Cookie", &cookie)], "{}");
    assert_eq!(refused.0, 400);
    assert!(refused.1.contains("as administrator to block"));
}

#[test]
fn switching_web_access_off_closes_the_door() {
    let (engine, web) = start();
    let origin = format!("http://127.0.0.1:{}", web.port);
    let cookie = sign_in(&web);
    engine.dispatch("updateSettings", &serde_json::json!({ "patch": { "webAccess": false } }), 0).unwrap();
    assert_eq!(send(web.port, "POST", "/api/status", &[("Origin", &origin), ("Cookie", &cookie)], "{}").0, 403);
    assert_eq!(send(web.port, "GET", "/", &[], "").0, 403);
    assert!(web.link().is_err());
}

#[test]
fn the_page_is_marked_as_served_by_the_engine() {
    let (_, web) = start();
    let (status, page) = send(web.port, "GET", "/", &[], "");
    assert_eq!(status, 200);
    assert!(page.contains("<meta name=\"guard-engine\""));
    assert!(page.to_lowercase().contains("content-security-policy"));
    assert_eq!(send(web.port, "GET", "/../Cargo.toml", &[], "").0, 404);
}
