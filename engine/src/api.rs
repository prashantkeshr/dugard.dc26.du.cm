//! The engine's one entry point: both the pipe and the web server call `dispatch`.
use crate::lists;
use crate::model::{AppBytes, AppInfo, BlockEvent, Blocklist, Bytes, Connection, LiveSample};
use crate::shield::Shield;
use crate::monitor::{End, Monitor, Seen};
use crate::redirect::Health;
use crate::store::{Result, Store};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::sync::{Arc, Mutex, RwLock};

pub const CANNOT_BLOCK: &str = "Run Dhurta Guard's engine as administrator to block";
/// Repeats of the same block within this time are one event.
const SAME_EVENT_MS: i64 = 10_000;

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
    shield: Mutex<Option<Box<dyn Shield>>>,
    /// Set with the shield; `status` reads this, never the shield, which can be busy for seconds.
    health: Mutex<Option<Arc<Health>>>,
    /// Blocked programs Windows could not block, by name.
    unblocked: Mutex<Vec<String>>,
    /// Domains refused right now; the lookup filter reads this without touching the shield.
    refused: RwLock<HashSet<&'static str>>,
    recent_events: Mutex<HashMap<String, i64>>,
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
            shield: Mutex::default(), health: Mutex::default(), unblocked: Mutex::default(), refused: RwLock::default(), recent_events: Mutex::default(),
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

    /// Gives the engine the means to block, and puts the saved choices into effect.
    pub fn set_shield(&self, shield: Box<dyn Shield>) {
        let mut slot = self.shield.lock().unwrap();
        *self.health.lock().unwrap() = Some(shield.health());
        if let Err(e) = self.apply_apps(shield.as_ref()) { eprintln!("{e}"); }
        if let Err(e) = self.apply_domains(shield.as_ref()) { eprintln!("{e}"); }
        *slot = Some(shield);
    }

    /// Lifts every block without changing what the user chose. For shutting down.
    pub fn release(&self) {
        self.refused.write().unwrap().clear();
        if let Some(shield) = &*self.shield.lock().unwrap() {
            if let Err(e) = shield.block_apps(&[]) { eprintln!("{e}"); }
            if let Err(e) = shield.filter_domains(false) { eprintln!("{e}"); }
        }
    }

    /// Tries again for programs that could not be blocked, such as one being updated.
    pub fn retry_blocks(&self) {
        if self.unblocked.lock().unwrap().is_empty() { return; }
        if let Some(shield) = &*self.shield.lock().unwrap() {
            if let Err(e) = self.apply_apps(shield.as_ref()) { eprintln!("{e}"); }
        }
    }

    fn apply_apps(&self, shield: &dyn Shield) -> Result<()> {
        let apps = {
            let store = self.store.lock().unwrap();
            if store.paused()? { Vec::new() } else { store.blocked()? }
        };
        *self.unblocked.lock().unwrap() = shield.block_apps(&apps)?;
        Ok(())
    }

    fn apply_domains(&self, shield: &dyn Shield) -> Result<()> {
        let domains = {
            let store = self.store.lock().unwrap();
            if store.paused()? { HashSet::new() } else { lists::domains(&store.lists()?) }
        };
        let filtering = !domains.is_empty();
        // only lookups sent to the filter are affected, so the names can be set first; a
        // later try by the redirect then refuses them without asking again
        if filtering { *self.refused.write().unwrap() = domains; }
        shield.filter_domains(filtering)?;
        if !filtering { self.refused.write().unwrap().clear(); }
        Ok(())
    }

    /// Saves a choice and enforces it; a choice that cannot be enforced is undone.
    fn choose(&self, apply: fn(&Engine, &dyn Shield) -> Result<()>, save: impl Fn(&Store, bool) -> Result<()>) -> Result<Value> {
        let shield = self.shield.lock().unwrap();
        let shield = shield.as_deref().ok_or(CANNOT_BLOCK)?;
        save(&self.store.lock().unwrap(), false)?;
        if let Err(problem) = apply(self, shield) {
            save(&self.store.lock().unwrap(), true)?;
            let _ = apply(self, shield);
            return Err(problem);
        }
        Ok(Value::Null)
    }

    fn protect(&self, on: bool) -> Result<Value> {
        let shield = self.shield.lock().unwrap();
        let shield = shield.as_deref().ok_or(CANNOT_BLOCK)?;
        self.store.lock().unwrap().set_paused(!on)?;
        // each on its own, and never undone: pausing must lift all it can
        let apps = self.apply_apps(shield);
        let domains = self.apply_domains(shield);
        apps.and(domains).map(|_| Value::Null)
    }

    pub fn blocks_domain(&self, name: &str) -> bool { lists::covers(&self.refused.read().unwrap(), name) }

    /// True the first time `key` is seen for a while.
    fn fresh(&self, key: &str, at: i64) -> bool {
        let mut recent = self.recent_events.lock().unwrap();
        if recent.len() > 1000 { recent.clear(); }
        let fresh = recent.get(key).is_none_or(|&last| at - last > SAME_EVENT_MS);
        if fresh { recent.insert(key.to_string(), at); }
        fresh
    }

    fn record(&self, event: BlockEvent) {
        if let Err(e) = self.store.lock().unwrap().add_event(&event) { eprintln!("Could not save a block: {e}"); }
    }

    pub fn blocked_domain(&self, name: &str, at: i64) {
        let host = name.trim_end_matches('.').to_ascii_lowercase();
        if !self.fresh(&host, at) { return; }
        let list_id = lists::list_of(&host).map(String::from);
        self.record(BlockEvent { at, app_id: None, host, reason: "list", list_id });
    }

    pub fn blocked_app(&self, app_id: &str, address: IpAddr, at: i64) {
        let address = address.to_canonical();
        let host = self.monitor.lock().unwrap().name_of(address).unwrap_or_else(|| address.to_string());
        if !self.fresh(&format!("{app_id} {host}"), at) { return; }
        self.record(BlockEvent { at, app_id: Some(app_id.to_string()), host, reason: "app", list_id: None });
        self.monitor.lock().unwrap().connection(Seen { pid: 0, app_id: app_id.to_string(), remote: (address, 0), protocol: "tcp", at, blocked: true });
    }

    fn apps(&self) -> Result<Vec<AppInfo>> {
        let store = self.store.lock().unwrap();
        let mut apps = store.apps()?;
        for mut chosen in store.blocked()? {
            chosen.blocked = true;
            match apps.iter_mut().find(|a| a.id == chosen.id) {
                Some(known) => known.blocked = true,
                None => apps.push(chosen),
            }
        }
        Ok(apps)
    }

    fn block_app(&self, id: &str, blocked: bool) -> Result<Value> {
        let app = self.apps()?.into_iter().find(|a| a.id == id).ok_or("Guard does not know that program")?;
        if blocked && app.protected { return Err(app.protected_reason.clone().unwrap_or_else(|| "Windows needs this to connect".into())); }
        if blocked && app.path.is_empty() { return Err("Guard does not know where that program is".into()); }
        self.choose(Engine::apply_apps, |store, undo| store.set_blocked(&app, blocked != undo))
    }

    fn enable_list(&self, id: &str, enabled: bool) -> Result<Value> {
        if !lists::LISTS.iter().any(|l| l.id == id) { return Err("There is no such list".into()); }
        let before = self.store.lock().unwrap().lists()?;
        let mut after: Vec<String> = before.iter().filter(|l| *l != id).cloned().collect();
        if enabled { after.push(id.to_string()); }
        self.choose(Engine::apply_domains, |store, undo| store.set_lists(if undo { &before } else { &after }))
    }

    fn status(&self) -> Result<Value> {
        let health = self.health.lock().unwrap().clone();
        let (paused, choices) = {
            let store = self.store.lock().unwrap();
            (store.paused()?, store.blocked()?.len() + store.lists()?.len())
        };
        let missed = self.unblocked.lock().unwrap().join(", ");
        let problem = self.problem()
            .or_else(|| health.as_ref().and_then(|h| h.problem()))
            .or_else(|| (!missed.is_empty()).then(|| format!("Not blocked, because the program file could not be read: {missed}")));
        let protection = match &health { None => "off", Some(_) if paused => "paused", Some(_) => "on" };
        let vpn = health.as_ref().is_some_and(|h| h.vpn());
        Ok(json!({ "source": "engine", "protection": protection, "vpnOverridesDns": vpn, "canBlock": health.is_some(), "choices": choices, "problem": problem }))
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
        monitor.connection(Seen { pid, app_id, remote, protocol, at, blocked: false });
    }

    /// An open TCP connection found in the Windows table.
    pub fn on_connection(&self, pid: u32, remote: End, at: i64) {
        if remote.0.is_loopback() || remote.0.is_unspecified() || self.monitor.lock().unwrap().locals.contains(&remote.0) { return; }
        let app_id = self.app_of(pid, at);
        self.monitor.lock().unwrap().connection(Seen { pid, app_id, remote, protocol: "tcp", at, blocked: false });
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
        let flag = |key: &str| params.get(key).and_then(Value::as_bool).ok_or_else(|| "On or off?".to_string());
        match method {
            "status" => self.status(),
            "apps" => to_json(&self.apps()?),
            "usage" => to_json(&self.store.lock().unwrap().usage(text("range").ok_or("Which range?")?, text("appId"), now)?),
            "connections" => {
                let limit = params.get("limit").and_then(Value::as_u64).unwrap_or(80).min(500) as usize;
                let monitor = self.monitor.lock().unwrap();
                let rows: Vec<Connection> = monitor.recent(limit).into_iter().map(|c| Connection {
                    id: format!("{}-{}-{}-{}-{}", c.pid, c.remote.0, c.remote.1, c.protocol, c.blocked),
                    blocked: c.blocked,
                    app_id: c.app_id,
                    host: monitor.name_of(c.remote.0),
                    address: c.remote.0.to_canonical().to_string(),
                    port: c.remote.1,
                    protocol: c.protocol,
                    country: None,
                    at: c.at,
                }).collect();
                to_json(&rows)
            }
            "live" => match self.problem.lock().unwrap().clone() {
                Some(problem) => Err(problem),
                None => to_json(&*self.live.lock().unwrap()),
            },
            "blockEvents" => to_json(&self.store.lock().unwrap().events(text("range").ok_or("Which range?")?, now)?),
            "blocklists" => {
                let enabled = self.store.lock().unwrap().lists()?;
                to_json(&lists::LISTS.iter().map(|l| Blocklist {
                    id: l.id, name: l.name, kind: l.kind, domains: l.domains.len(), enabled: enabled.iter().any(|e| e == l.id),
                }).collect::<Vec<_>>())
            }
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
            "setAppBlocked" | "setListEnabled" | "setProtection" if self.health.lock().unwrap().is_none() => Err(CANNOT_BLOCK.into()),
            "setAppBlocked" => self.block_app(text("id").ok_or("Which program?")?, flag("blocked")?),
            "setListEnabled" => self.enable_list(text("id").ok_or("Which list?")?, flag("enabled")?),
            "setProtection" => self.protect(flag("on")?),
            _ => Err(format!("Unknown request {method}")),
        }
    }
}

fn to_json<T: serde::Serialize + ?Sized>(value: &T) -> Result<Value> {
    serde_json::to_value(value).map_err(|e| e.to_string())
}
