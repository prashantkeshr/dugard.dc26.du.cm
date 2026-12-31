//! JSON shapes matching ui/src/bridge/types.ts.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct Bytes { pub down: u64, pub up: u64 }

impl Bytes {
    pub fn add(&mut self, other: Bytes) { self.down += other.down; self.up += other.up; }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppInfo {
    pub id: String,
    pub name: String,
    pub path: String,
    pub publisher: Option<String>,
    pub services: Vec<String>,
    pub system: bool,
    pub protected: bool,
    pub blocked: bool,
    /// Why `protected` is set, in words for the user.
    pub protected_reason: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Bucket { pub start: i64, pub down: u64, pub up: u64, pub measured: bool }

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AppBytes { pub app_id: String, pub down: u64, pub up: u64 }

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Usage { pub range: String, pub since: i64, pub measured_since: Option<i64>, pub total: Bytes, pub buckets: Vec<Bucket>, pub by_app: Vec<AppBytes> }

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    pub id: String,
    pub app_id: String,
    pub host: Option<String>,
    pub address: String,
    pub port: u16,
    pub protocol: &'static str,
    pub country: Option<String>,
    pub at: i64,
    pub blocked: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings { pub start_with_windows: bool, pub web_access: bool, pub history_days: u32, pub region: String }

impl Default for Settings {
    fn default() -> Self { Settings { start_with_windows: false, web_access: true, history_days: 90, region: "IN".into() } }
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct LiveSample { pub at: i64, pub total: Bytes, pub apps: Vec<AppBytes> }

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BlockEvent { pub at: i64, pub app_id: Option<String>, pub host: String, pub reason: &'static str, pub list_id: Option<String> }

#[derive(Serialize, Clone, Debug)]
pub struct Blocklist { pub id: &'static str, pub name: &'static str, pub kind: &'static str, pub enabled: bool, pub domains: usize }
