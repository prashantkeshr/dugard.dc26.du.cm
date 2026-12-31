//! The engine's one entry point: both the pipe and the web server call `dispatch`.
use crate::model::{AppBytes, AppInfo, Bytes, Connection, LiveSample};
use crate::monitor::{End, Monitor, Seen};
use crate::store::{Result, Store};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;

pub const NOT_YET: &str = "Blocking arrives in the next stage";

pub type Resolve = Box<dyn Fn(u32) -> AppInfo + Send + Sync>;

#[derive(Default)]
struct Programs { by_pid: HashMap<u32, (i64, String)>, by_id: HashMap<String, AppInfo> }

pub struct Engine {
    store: Mutex<Store>,
    monitor: Mutex<Monitor>,
    programs: Mutex<Programs>,
    resolve: Resolve,
    live: Mutex<LiveSample>,
    last_tick: Mutex<Option<i64>>,
    problem: Mutex<Option<String>>,
    link: Mutex<Option<Box<dyn Fn() -> Result<String> + Send + Sync>>>,
}

/// A process not heard from for this long is forgotten, so its id can be looked up afresh.
const FORGET_MS: i64 = 60_000;

impl Engine {
    pub fn new(store: Store, resolve: Resolve, locals: Vec<IpAddr>) -> Engine {
        let mut monitor = Monitor::default();
        monitor.locals = locals.into_iter().collect();
        Engine {
            store: Mutex::new(store), monitor: Mutex::new(monitor), programs: Mutex::default(), resolve,
            live: Mutex::default(), last_tick: Mutex::default(), problem: Mutex::default(), link: Mutex::default(),
        }
    }

    pub fn set_locals(&self, locals: Vec<IpAddr>) { self.monitor.lock().unwrap().locals = locals.into_iter().collect(); }
    pub fn set_problem(&self, problem: &str) { *self.problem.lock().unwrap() = Some(problem.to_string()); }
    pub fn set_web_link(&self, make: Box<dyn Fn() -> Result<String> + Send + Sync>) { *self.link.lock().unwrap() = Some(make); }
    pub fn web_access(&self) -> bool { self.store.lock().unwrap().settings().map(|s| s.web_access).unwrap_or(false) }

    pub fn clear_problem(&self) { *self.problem.lock().unwrap() = None; }
    pub fn problem(&self) -> Option<String> { self.problem.lock().unwrap().clone() }

    /// Looks a new process up while it is probably still running. Known ones cost a map read,
    /// and the slow lookup happens without holding any lock.
    fn app_of(&self, pid: u32, at: i64) -> String {
        if let Some(entry) = self.programs.lock().unwrap().by_pid.get_mut(&pid) {
            entry.0 = at;
            return entry.1.clone();
        }
        let id = self.remember((self.resolve)(pid));
        self.programs.lock().unwrap().by_pid.insert(pid, (at, id.clone()));
        id
    }

    fn remember(&self, info: AppInfo) -> String {
        let id = info.id.clone();
        let changed = self.programs.lock().unwrap().by_id.get(&id) != Some(&info);
        if changed {
            let _ = self.store.lock().unwrap().upsert_app(&info);
            self.programs.lock().unwrap().by_id.insert(id.clone(), info);
        }
        id
    }

    /// Called every few seconds: notices reused process ids without losing the names of
    /// programs that have since exited.
    pub fn refresh(&self, now: i64) {
        let pids: Vec<u32> = {
            let mut programs = self.programs.lock().unwrap();
            programs.by_pid.retain(|_, (seen, _)| now - *seen < FORGET_MS);
            programs.by_pid.keys().copied().collect()
        };
        for pid in pids {
            let info = (self.resolve)(pid);
            if info.id == "unknown" { continue; }
            let id = self.remember(info);
            if let Some(entry) = self.programs.lock().unwrap().by_pid.get_mut(&pid) { entry.1 = id; }
        }
    }

    pub fn on_send(&self, pid: u32, protocol: &'static str, size: u32, source: End, destination: End, at: i64) {
        self.packet(pid, protocol, Bytes { down: 0, up: size.into() }, source, destination, at);
    }

    pub fn on_recv(&self, pid: u32, protocol: &'static str, size: u32, source: End, destination: End, at: i64) {
        self.packet(pid, protocol, Bytes { down: size.into(), up: 0 }, source, destination, at);
    }

    fn packet(&self, pid: u32, protocol: &'static str, bytes: Bytes, source: End, destination: End, at: i64) {
        let Some(remote) = self.monitor.lock().unwrap().remote(source, destination) else { return };
        let app_id = self.app_of(pid, at);
        let mut monitor = self.monitor.lock().unwrap();
        monitor.count(&app_id, bytes);
        monitor.connection(Seen { pid, app_id, remote, protocol, at });
    }

    /// An open TCP connection found in the Windows table.
    pub fn on_connection(&self, pid: u32, remote: End, at: i64) {
        if remote.0.is_loopback() || remote.0.is_unspecified() || self.monitor.lock().unwrap().locals.contains(&remote.0) { return; }
        let app_id = self.app_of(pid, at);
        self.monitor.lock().unwrap().connection(Seen { pid, app_id, remote, protocol: "tcp", at });
    }

    pub fn on_dns(&self, name: &str, results: &str) { self.monitor.lock().unwrap().dns(name, results); }

    /// Called about once a second: saves what was counted and works out speeds.
    pub fn tick(&self, now: i64) {
        let counted = self.monitor.lock().unwrap().drain();
        let elapsed = self.last_tick.lock().unwrap().replace(now).map_or(1000, |last| (now - last).max(1)) as u64;
        let per_second = |n: u64| n * 1000 / elapsed;
        let mut sample = LiveSample { at: now, ..Default::default() };
        let measuring = self.problem.lock().unwrap().is_none();
        let store = self.store.lock().unwrap();
        if measuring {
            if let Err(e) = store.mark_measured(now) { eprintln!("Could not save the measured time: {e}"); }
        }
        for (app_id, bytes) in counted {
            if bytes == Bytes::default() { continue; }
            if let Err(e) = store.add(now, &app_id, bytes.down, bytes.up) { eprintln!("Could not save usage: {e}"); }
            let speed = Bytes { down: per_second(bytes.down), up: per_second(bytes.up) };
            sample.total.add(speed);
            sample.apps.push(AppBytes { app_id, down: speed.down, up: speed.up });
        }
        *self.live.lock().unwrap() = sample;
    }

    pub fn tidy(&self, now: i64) {
        let store = self.store.lock().unwrap();
        let days = store.settings().map(|s| s.history_days).unwrap_or(90);
        if let Err(e) = store.rollup(now).and_then(|_| store.prune(now, days)) { eprintln!("Could not tidy history: {e}"); }
    }

    pub fn dispatch(&self, method: &str, params: &Value, now: i64) -> Result<Value> {
        let text = |key: &str| params.get(key).and_then(Value::as_str);
        match method {
            "status" => Ok(json!({ "source": "engine", "protection": "off", "vpnOverridesDns": false, "canBlock": false, "problem": *self.problem.lock().unwrap() })),
            "apps" => to_json(&self.store.lock().unwrap().apps()?),
            "usage" => to_json(&self.store.lock().unwrap().usage(text("range").ok_or("Which range?")?, text("appId"), now)?),
            "connections" => {
                let limit = params.get("limit").and_then(Value::as_u64).unwrap_or(80).min(500) as usize;
                let monitor = self.monitor.lock().unwrap();
                let rows: Vec<Connection> = monitor.recent(limit).into_iter().map(|c| Connection {
                    id: format!("{}-{}-{}-{}", c.pid, c.remote.0, c.remote.1, c.protocol),
                    app_id: c.app_id,
                    host: monitor.name_of(c.remote.0),
                    address: c.remote.0.to_canonical().to_string(),
                    port: c.remote.1,
                    protocol: c.protocol,
                    country: None,
                    at: c.at,
                    blocked: false,
                }).collect();
                to_json(&rows)
            }
            "live" => match self.problem.lock().unwrap().clone() {
                Some(problem) => Err(problem),
                None => to_json(&*self.live.lock().unwrap()),
            },
            "blockEvents" | "blocklists" => Ok(json!([])),
            "settings" => to_json(&self.store.lock().unwrap().settings()?),
            "updateSettings" => {
                self.store.lock().unwrap().update_settings(params.get("patch").ok_or("Nothing to change")?)?;
                Ok(Value::Null)
            }
            "clearHistory" => {
                self.store.lock().unwrap().clear(now)?;
                self.monitor.lock().unwrap().clear();
                *self.programs.lock().unwrap() = Programs::default();
                Ok(Value::Null)
            }
            "webLink" => match &*self.link.lock().unwrap() {
                Some(make) => Ok(json!(make()?)),
                None => Err("Web access is not running".into()),
            },
            "setAppBlocked" | "setListEnabled" | "setProtection" => Err(NOT_YET.into()),
            _ => Err(format!("Unknown request {method}")),
        }
    }
}

fn to_json<T: serde::Serialize + ?Sized>(value: &T) -> Result<Value> {
    serde_json::to_value(value).map_err(|e| e.to_string())
}
