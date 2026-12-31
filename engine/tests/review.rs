use guard_engine::api::Engine;
use guard_engine::model::AppInfo;
use guard_engine::store::Store;
use guard_engine::{capture, secure, web};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{IpAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const NOW: i64 = 1_798_700_000_000;
fn ip(s: &str) -> IpAddr { s.parse().unwrap() }
fn plain() -> Engine { Engine::new(Store::memory().unwrap(), Box::new(|_| Default::default()), vec![]) }
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("guard-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

// 1: the engine only keeps its database in a folder nobody else could have prepared
#[test]
fn a_fresh_data_folder_is_accepted_again() {
    let user = secure::current_user_sid().unwrap();
    let dir = scratch("fresh");
    let sddl = format!("D:PAI(A;OICI;FA;;;{user})");
    secure::folder(&dir, &sddl, &[&user, "S-1-5-32-544"]).unwrap();
    secure::folder(&dir, &sddl, &[&user, "S-1-5-32-544"]).unwrap();
    std::fs::write(dir.join("x"), b"x").unwrap();
}

#[test]
fn a_folder_someone_else_made_is_refused() {
    let dir = scratch("planted");
    std::fs::create_dir(&dir).unwrap();
    let error = secure::folder(&dir, "D:PAI(A;OICI;FA;;;BA)", &["S-1-5-18"]).unwrap_err();
    assert!(error.contains("not safe"), "{error}");
}

#[test]
fn a_redirected_folder_is_refused() {
    let user = secure::current_user_sid().unwrap();
    let (target, link) = (scratch("target"), scratch("junction"));
    std::fs::create_dir(&target).unwrap();
    assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(&target).status().unwrap().success());
    assert!(secure::folder(&link, "D:PAI(A;OICI;FA;;;BA)", &[&user, "S-1-5-32-544"]).is_err());
    std::fs::remove_dir(&link).unwrap();
}

#[test]
fn an_elevated_engine_will_not_take_a_folder_from_the_command_line() {
    assert!(secure::data_folder(true, Some("C:\\somewhere".into())).is_err());
    assert!(secure::data_folder(false, Some(scratch("dev").display().to_string())).is_ok());
}

// 2 and 5: the web server
fn served() -> (Arc<Engine>, Arc<web::Web>) {
    let engine = Arc::new(plain());
    let web = web::start(engine.clone(), 0).unwrap();
    (engine, web)
}
fn exchange(port: u16, request: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    let _ = stream.write_all(request.as_bytes());
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    String::from_utf8_lossy(&answer).into_owned()
}
fn get(port: u16) -> String { exchange(port, &format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n")) }

#[test]
fn a_stalled_request_does_not_block_others() {
    let (_, web) = served();
    let mut stuck = TcpStream::connect(("127.0.0.1", web.port)).unwrap();
    stuck.write_all(format!("POST /api/status HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Length: 5000\r\n\r\n", web.port).as_bytes()).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    assert!(get(web.port).starts_with("HTTP/1.1 200"));
}

#[test]
fn an_endless_header_is_cut_off() {
    let (_, web) = served();
    let answer = exchange(web.port, &format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nX: {}", web.port, "a".repeat(200_000)));
    assert!(!answer.starts_with("HTTP/1.1 200"));
    assert!(get(web.port).starts_with("HTTP/1.1 200"));
}

#[test]
fn refusals_are_readable_by_the_screens() {
    let (_, web) = served();
    let p = web.port;
    let answer = exchange(p, &format!("POST /api/status HTTP/1.1\r\nHost: 127.0.0.1:{p}\r\nOrigin: http://127.0.0.1:{p}\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"));
    let body: Value = serde_json::from_str(answer.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    assert!(body["error"].as_str().unwrap().contains("from the app window"));
}

// 3: measuring that stops is reported, then restarted
#[test]
fn capture_that_ends_is_reported_and_restarted() {
    let engine = plain();
    let during = AtomicBool::new(false);
    capture::cycle(&engine, || Ok(Box::new(|| during.store(engine.problem().is_none(), Ordering::SeqCst))));
    assert!(during.load(Ordering::SeqCst), "no problem while running");
    assert!(engine.problem().unwrap().contains("stopped"));
    capture::cycle(&engine, || Err("Windows refused".into()));
    assert_eq!(engine.problem().as_deref(), Some("Windows refused"));
    capture::cycle(&engine, || Ok(Box::new(|| assert!(engine.problem().is_none()))));
}

// 4: hours the engine was not measuring are not zero use
#[test]
fn usage_says_which_hours_were_measured() {
    use chrono::{Local, TimeZone};
    let at = |h, m, s| Local.with_ymd_and_hms(2026, 12, 31, h, m, s).unwrap().timestamp_millis();
    let engine = plain();
    engine.tick(at(9, 30, 0));
    engine.tick(at(9, 30, 1));
    engine.set_problem("off");
    engine.tick(at(11, 0, 0));
    let usage = engine.dispatch("usage", &json!({ "range": "today" }), at(12, 0, 0)).unwrap();
    let measured: Vec<bool> = usage["buckets"].as_array().unwrap().iter().map(|b| b["measured"].as_bool().unwrap()).collect();
    assert_eq!(measured.iter().filter(|m| **m).count(), 1);
    assert!(measured[9]);
    assert_eq!(usage["measuredSince"], at(9, 30, 0));
    engine.dispatch("clearHistory", &json!({}), at(12, 0, 0)).unwrap();
    assert!(engine.dispatch("usage", &json!({ "range": "today" }), at(12, 0, 0)).unwrap()["measuredSince"].is_null());
}

// 7: a program that has exited keeps its name; a reused id is noticed
#[test]
fn names_survive_exit_and_follow_reuse() {
    let answer = Arc::new(std::sync::Mutex::new("first"));
    let from = answer.clone();
    let engine = Engine::new(Store::memory().unwrap(), Box::new(move |_| {
        let id = *from.lock().unwrap();
        AppInfo { id: id.into(), name: id.into(), ..Default::default() }
    }), vec![ip("192.168.1.5")]);
    let send = |at| engine.on_send(9, "tcp", 10, (ip("192.168.1.5"), 1), (ip("8.8.8.8"), 443), at);
    let top = |at| engine.dispatch("connections", &json!({ "limit": 1 }), at).unwrap()[0]["appId"].clone();
    send(NOW);
    *answer.lock().unwrap() = "unknown";
    engine.refresh(NOW + 11_000);
    send(NOW + 12_000);
    assert_eq!(top(NOW), "first");
    *answer.lock().unwrap() = "second";
    engine.refresh(NOW + 22_000);
    send(NOW + 23_000);
    assert_eq!(top(NOW), "second");
}
