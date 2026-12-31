use guard_engine::api::{Engine, CANNOT_BLOCK};
use guard_engine::model::AppInfo;
use guard_engine::store::Store;
use serde_json::{json, Value};
use std::net::IpAddr;

fn ip(s: &str) -> IpAddr { s.parse().unwrap() }
fn engine() -> Engine {
    Engine::new(Store::memory().unwrap(), Box::new(|pid| AppInfo { id: format!("app{pid}"), name: format!("App {pid}"), ..Default::default() }), vec![ip("192.168.1.5")])
}
const NOW: i64 = 1_798_700_000_000;
fn call(e: &Engine, method: &str, params: Value) -> Value { e.dispatch(method, &params, NOW + 2000).unwrap() }

#[test]
fn traffic_is_counted_per_program_and_direction() {
    let e = engine();
    e.tick(NOW);
    e.on_send(7, "tcp", 100, (ip("192.168.1.5"), 5000), (ip("93.184.216.34"), 443), NOW);
    // receive events can list the far end as the source
    e.on_recv(7, "udp", 900, (ip("93.184.216.34"), 443), (ip("192.168.1.5"), 5000), NOW);
    e.tick(NOW + 2000);
    let usage = call(&e, "usage", json!({ "range": "today" }));
    assert_eq!(usage["total"], json!({ "down": 900, "up": 100 }));
    assert_eq!(usage["byApp"][0]["appId"], "app7");
    let live = call(&e, "live", json!({}));
    assert_eq!(live["total"], json!({ "down": 450, "up": 50 }));
    let connections = call(&e, "connections", json!({ "limit": 10 }));
    assert_eq!(connections[0]["address"], "93.184.216.34");
    assert_eq!(connections[0]["port"], 443);
    assert_eq!(connections[0]["blocked"], false);
    assert_eq!(call(&e, "apps", json!({}))[0]["name"], "App 7");
}

#[test]
fn loopback_and_own_addresses_are_ignored() {
    let e = engine();
    e.tick(NOW);
    e.on_send(1, "tcp", 100, (ip("127.0.0.1"), 1), (ip("127.0.0.1"), 2), NOW);
    e.on_send(1, "tcp", 100, (ip("::1"), 1), (ip("::1"), 2), NOW);
    e.on_send(1, "tcp", 100, (ip("192.168.1.5"), 1), (ip("192.168.1.5"), 2), NOW);
    e.tick(NOW + 1000);
    assert_eq!(call(&e, "usage", json!({ "range": "today" }))["total"]["up"], 0);
    assert!(call(&e, "connections", json!({ "limit": 10 })).as_array().unwrap().is_empty());
}

#[test]
fn dns_answers_name_connections() {
    let e = engine();
    e.on_dns("example.com", "type: 5 edge.example.com;::ffff:93.184.216.34;2606:2800::1;");
    e.on_connection(3, (ip("93.184.216.34"), 443), NOW);
    e.on_connection(3, (ip("93.184.216.34"), 443), NOW + 1);
    e.on_connection(3, (ip("2606:2800::1"), 443), NOW);
    let rows = call(&e, "connections", json!({ "limit": 10 }));
    assert_eq!(rows.as_array().unwrap().len(), 2);
    assert!(rows.as_array().unwrap().iter().all(|r| r["host"] == "example.com"));
}

#[test]
fn it_is_honest_about_being_read_only() {
    let e = engine();
    let status = call(&e, "status", json!({}));
    assert_eq!((status["source"].as_str(), status["protection"].as_str(), status["canBlock"].as_bool()), (Some("engine"), Some("off"), Some(false)));
    for method in ["setAppBlocked", "setListEnabled", "setProtection"] {
        e.on_connection(1, (ip("93.184.216.34"), 443), NOW);
        let params = json!({ "id": if method == "setListEnabled" { "trackers" } else { "app1" }, "blocked": true, "enabled": true, "on": true });
        assert_eq!(e.dispatch(method, &params, NOW).unwrap_err(), CANNOT_BLOCK);
    }
    assert_eq!(call(&e, "blockEvents", json!({ "range": "7d" })), json!([]));
    assert_eq!(call(&e, "blocklists", json!({})).as_array().unwrap().len(), 3);
    assert!(e.dispatch("nonsense", &json!({}), NOW).is_err());
}

#[test]
fn without_capture_live_figures_are_an_error_not_zero() {
    let e = engine();
    e.set_problem("Run as administrator to measure traffic");
    assert_eq!(e.dispatch("live", &json!({}), NOW).unwrap_err(), "Run as administrator to measure traffic");
    assert_eq!(call(&e, "status", json!({}))["problem"], "Run as administrator to measure traffic");
}

#[test]
fn settings_and_history_can_be_changed() {
    let e = engine();
    call(&e, "updateSettings", json!({ "patch": { "region": "US" } }));
    assert_eq!(call(&e, "settings", json!({}))["region"], "US");
    e.on_send(7, "tcp", 100, (ip("192.168.1.5"), 1), (ip("8.8.8.8"), 443), NOW);
    e.tick(NOW);
    call(&e, "clearHistory", json!({}));
    assert_eq!(call(&e, "usage", json!({ "range": "today" }))["total"]["up"], 0);
    assert!(call(&e, "connections", json!({ "limit": 5 })).as_array().unwrap().is_empty());
}
