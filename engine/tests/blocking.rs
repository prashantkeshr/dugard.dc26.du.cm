use guard_engine::api::Engine;
use guard_engine::model::AppInfo;
use guard_engine::redirect::Health;
use guard_engine::shield::Shield;
use guard_engine::store::Store;
use serde_json::{json, Value};
use std::net::IpAddr;
use std::sync::{Arc, Mutex};

const NOW: i64 = 1_798_700_000_000;

#[derive(Default)]
struct Fake { apps: Mutex<Vec<String>>, dns: Mutex<bool>, fail_dns: Mutex<bool>, fail_restore: Mutex<bool>, missing: Mutex<Vec<String>>, health: Arc<Health> }
struct Handle(Arc<Fake>);
impl Shield for Handle {
    fn block_apps(&self, apps: &[AppInfo]) -> Result<Vec<String>, String> {
        *self.0.apps.lock().unwrap() = apps.iter().map(|a| a.id.clone()).collect();
        Ok(self.0.missing.lock().unwrap().clone())
    }
    fn filter_domains(&self, on: bool) -> Result<(), String> {
        if on && *self.0.fail_dns.lock().unwrap() {
            self.0.health.report(Some("port 53 is taken".into()));
            return Err("port 53 is taken".into());
        }
        if !on && *self.0.fail_restore.lock().unwrap() { return Err("Windows did not put the DNS servers back".into()); }
        *self.0.dns.lock().unwrap() = on;
        Ok(())
    }
    fn health(&self) -> Arc<Health> { self.0.health.clone() }
}

fn app(pid: u32) -> AppInfo {
    let id = format!(r"c:\apps\{pid}.exe");
    AppInfo { id: id.clone(), name: format!("App {pid}"), path: id, protected: pid == 9, ..Default::default() }
}
fn engine() -> (Engine, Arc<Fake>) {
    let fake = Arc::new(Fake::default());
    let e = Engine::new(Store::memory().unwrap(), Box::new(app), vec!["192.168.1.5".parse::<IpAddr>().unwrap()]);
    for pid in [7, 9] {
        e.on_connection(pid, ("93.184.216.34".parse().unwrap(), 443), NOW);
    }
    e.set_shield(Box::new(Handle(fake.clone())));
    (e, fake)
}
fn call(e: &Engine, method: &str, params: Value) -> Result<Value, String> { e.dispatch(method, &params, NOW) }
fn status(e: &Engine) -> Value { call(e, "status", json!({})).unwrap() }
const SEVEN: &str = r"c:\apps\7.exe";

#[test]
fn without_a_shield_nothing_claims_to_block() {
    let e = Engine::new(Store::memory().unwrap(), Box::new(app), vec![]);
    assert_eq!(status(&e)["canBlock"], false);
    assert_eq!(status(&e)["protection"], "off");
    assert!(call(&e, "setListEnabled", json!({ "id": "trackers", "enabled": true })).is_err());
}

#[test]
fn a_program_is_blocked_shown_as_blocked_and_released() {
    let (e, fake) = engine();
    assert_eq!(status(&e)["canBlock"], true);
    assert_eq!(status(&e)["protection"], "on");
    call(&e, "setAppBlocked", json!({ "id": SEVEN, "blocked": true })).unwrap();
    assert_eq!(*fake.apps.lock().unwrap(), vec![SEVEN.to_string()]);
    assert_eq!(call(&e, "apps", json!({})).unwrap()[0]["blocked"], true);
    // what was seen before the block got through, and still says so
    let rows = || call(&e, "connections", json!({ "limit": 9 })).unwrap().as_array().unwrap().clone();
    assert!(rows().iter().all(|c| c["blocked"] == false));
    e.blocked_app(SEVEN, "1.2.3.4".parse().unwrap(), NOW);
    assert!(rows().iter().any(|c| c["appId"] == SEVEN && c["address"] == "1.2.3.4" && c["blocked"] == true));
    call(&e, "setAppBlocked", json!({ "id": SEVEN, "blocked": false })).unwrap();
    assert!(fake.apps.lock().unwrap().is_empty());
}

#[test]
fn protected_and_unknown_programs_are_refused() {
    let (e, fake) = engine();
    assert!(call(&e, "setAppBlocked", json!({ "id": r"c:\apps\9.exe", "blocked": true })).is_err());
    assert!(call(&e, "setAppBlocked", json!({ "id": "nope", "blocked": true })).is_err());
    assert!(fake.apps.lock().unwrap().is_empty());
}

#[test]
fn domains_are_filtered_only_while_a_list_is_on_and_not_paused() {
    let (e, fake) = engine();
    let dns = || *fake.dns.lock().unwrap();
    assert!(!dns(), "lists start off");
    assert!(!e.blocks_domain("doubleclick.net"));
    call(&e, "setListEnabled", json!({ "id": "trackers", "enabled": true })).unwrap();
    assert!(dns());
    assert!(e.blocks_domain("Stats.G.DoubleClick.net."));
    call(&e, "setProtection", json!({ "on": false })).unwrap();
    assert!(!dns() && !e.blocks_domain("doubleclick.net"));
    assert_eq!(status(&e)["protection"], "paused");
    call(&e, "setProtection", json!({ "on": true })).unwrap();
    assert!(dns());
    call(&e, "setListEnabled", json!({ "id": "trackers", "enabled": false })).unwrap();
    assert!(!dns());
}

#[test]
fn pausing_releases_blocked_programs() {
    let (e, fake) = engine();
    call(&e, "setAppBlocked", json!({ "id": SEVEN, "blocked": true })).unwrap();
    call(&e, "setProtection", json!({ "on": false })).unwrap();
    assert!(fake.apps.lock().unwrap().is_empty());
    assert_eq!(call(&e, "apps", json!({})).unwrap()[0]["blocked"], true, "the switch stays where the user left it");
    call(&e, "setProtection", json!({ "on": true })).unwrap();
    assert_eq!(fake.apps.lock().unwrap().len(), 1);
}

#[test]
fn a_list_that_cannot_be_applied_stays_off() {
    let (e, fake) = engine();
    *fake.fail_dns.lock().unwrap() = true;
    assert_eq!(call(&e, "setListEnabled", json!({ "id": "trackers", "enabled": true })).unwrap_err(), "port 53 is taken");
    assert_eq!(call(&e, "blocklists", json!({})).unwrap()[0]["enabled"], false);
}

#[test]
fn blocked_things_are_recorded_and_cleared() {
    let (e, _) = engine();
    call(&e, "setListEnabled", json!({ "id": "trackers", "enabled": true })).unwrap();
    e.blocked_domain("doubleclick.net", NOW);
    e.blocked_domain("doubleclick.net", NOW + 500); // the same lookup retried
    e.blocked_app(SEVEN, "93.184.216.34".parse().unwrap(), NOW);
    let events = call(&e, "blockEvents", json!({ "range": "today" })).unwrap();
    assert_eq!(events.as_array().unwrap().len(), 2);
    assert_eq!(events[0]["reason"], "list");
    assert_eq!(events[0]["listId"], "trackers");
    assert_eq!(events[1]["appId"], SEVEN);
    call(&e, "clearHistory", json!({})).unwrap();
    assert_eq!(call(&e, "blockEvents", json!({ "range": "today" })).unwrap(), json!([]));
}

#[test]
fn a_dns_failure_does_not_stop_programs_being_blocked() {
    let (e, fake) = engine();
    call(&e, "setListEnabled", json!({ "id": "trackers", "enabled": true })).unwrap();
    *fake.fail_dns.lock().unwrap() = true;
    call(&e, "setAppBlocked", json!({ "id": SEVEN, "blocked": true })).unwrap();
    assert_eq!(fake.apps.lock().unwrap().len(), 1);
}

#[test]
fn saved_choices_that_cannot_be_enforced_are_said_out_loud() {
    let fake = Arc::new(Fake::default());
    let store = Store::memory().unwrap();
    store.set_lists(&["trackers".into()]).unwrap();
    let e = Engine::new(store, Box::new(app), vec![]);
    *fake.fail_dns.lock().unwrap() = true;
    e.set_shield(Box::new(Handle(fake.clone())));
    assert_eq!(status(&e)["problem"], "port 53 is taken");
    // names are still refused once a later try succeeds
    assert!(e.blocks_domain("doubleclick.net"));
}

#[test]
fn a_program_that_could_not_be_blocked_is_named_and_retried() {
    let (e, fake) = engine();
    *fake.missing.lock().unwrap() = vec!["App 7".into()];
    call(&e, "setAppBlocked", json!({ "id": SEVEN, "blocked": true })).unwrap();
    assert!(status(&e)["problem"].as_str().unwrap().contains("App 7"));
    fake.missing.lock().unwrap().clear();
    e.retry_blocks();
    assert!(status(&e)["problem"].is_null());
}

#[test]
fn pause_is_kept_even_if_windows_is_slow_to_give_way() {
    let (e, fake) = engine();
    call(&e, "setAppBlocked", json!({ "id": SEVEN, "blocked": true })).unwrap();
    *fake.fail_restore.lock().unwrap() = true;
    assert!(call(&e, "setProtection", json!({ "on": false })).is_err());
    assert_eq!(status(&e)["protection"], "paused");
    assert!(fake.apps.lock().unwrap().is_empty());
}

#[test]
fn status_says_when_nothing_has_been_chosen() {
    let (e, _) = engine();
    assert_eq!(status(&e)["choices"], 0);
    call(&e, "setListEnabled", json!({ "id": "trackers", "enabled": true })).unwrap();
    assert_eq!(status(&e)["choices"], 1);
}
