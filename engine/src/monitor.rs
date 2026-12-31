//! What has been seen since the last tick, plus recent connections and DNS names.
use crate::model::Bytes;
use std::collections::{HashMap, HashSet, VecDeque};
use std::net::IpAddr;

const MAX_CONNECTIONS: usize = 500;
const MAX_NAMES: usize = 20_000;

pub type End = (IpAddr, u16);

#[derive(Clone, Debug)]
pub struct Seen { pub pid: u32, pub app_id: String, pub remote: End, pub protocol: &'static str, pub at: i64, pub blocked: bool }

#[derive(Default)]
pub struct Monitor {
    pub locals: HashSet<IpAddr>,
    pending: HashMap<String, Bytes>,
    connections: VecDeque<Seen>,
    names: HashMap<IpAddr, String>,
}

impl Monitor {
    /// The far end of a packet, or None for traffic that stays inside this machine.
    pub fn remote(&self, source: End, destination: End) -> Option<End> {
        let inside = |ip: IpAddr| ip.is_loopback() || self.locals.contains(&ip);
        if source.0.is_loopback() || destination.0.is_loopback() || (inside(source.0) && inside(destination.0)) {
            return None;
        }
        Some(if inside(destination.0) { source } else { destination })
    }

    pub fn count(&mut self, app_id: &str, bytes: Bytes) {
        self.pending.entry(app_id.to_string()).or_default().add(bytes);
    }

    pub fn connection(&mut self, seen: Seen) {
        if let Some(i) = self.connections.iter().position(|c| c.pid == seen.pid && c.remote == seen.remote && c.protocol == seen.protocol && c.blocked == seen.blocked) {
            self.connections.remove(i);
        }
        self.connections.push_front(seen);
        self.connections.truncate(MAX_CONNECTIONS);
    }

    /// `results` is the DNS client's "addr;addr;type: 5 alias;" list.
    pub fn dns(&mut self, name: &str, results: &str) {
        if self.names.len() > MAX_NAMES { self.names.clear(); }
        for part in results.split(';') {
            if let Ok(ip) = part.trim().parse::<IpAddr>() {
                self.names.insert(ip.to_canonical(), name.trim_end_matches('.').to_string());
            }
        }
    }

    pub fn name_of(&self, ip: IpAddr) -> Option<String> { self.names.get(&ip.to_canonical()).cloned() }
    pub fn recent(&self, limit: usize) -> Vec<Seen> { self.connections.iter().take(limit).cloned().collect() }
    pub fn drain(&mut self) -> HashMap<String, Bytes> { std::mem::take(&mut self.pending) }
    pub fn clear(&mut self) { self.pending.clear(); self.connections.clear(); }
}
