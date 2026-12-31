//! History on disk. Traffic is kept per minute, then rolled into quarter hours,
//! which still line up with local midnight in every time zone.
use crate::model::{AppBytes, AppInfo, BlockEvent, Bucket, Bytes, Settings, Usage};
use chrono::{Days, Local, NaiveTime, TimeZone};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::BTreeMap;
use std::path::Path;

const MINUTE: i64 = 60_000;
const QUARTER: i64 = 15 * MINUTE;
const DAY: i64 = 86_400_000;

pub type Result<T> = std::result::Result<T, String>;
fn text<E: std::fmt::Display>(e: E) -> String { e.to_string() }

pub struct Store { db: Connection }

impl Store {
    pub fn open(path: &Path) -> Result<Store> { Store::with(Connection::open(path).map_err(text)?) }
    pub fn memory() -> Result<Store> { Store::with(Connection::open_in_memory().map_err(text)?) }

    fn with(db: Connection) -> Result<Store> {
        db.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS usage(start INTEGER, app TEXT, down INTEGER, up INTEGER, PRIMARY KEY(start, app));
             CREATE TABLE IF NOT EXISTS apps(id TEXT PRIMARY KEY, info TEXT);
             CREATE TABLE IF NOT EXISTS kv(key TEXT PRIMARY KEY, value TEXT);
             CREATE TABLE IF NOT EXISTS measured(start INTEGER PRIMARY KEY, end INTEGER);
             CREATE TABLE IF NOT EXISTS blocked(id TEXT PRIMARY KEY, info TEXT);
             CREATE TABLE IF NOT EXISTS events(at INTEGER, app TEXT, host TEXT, reason TEXT, list TEXT);
             PRAGMA secure_delete=ON;",
        ).map_err(text)?;
        Ok(Store { db })
    }

    pub fn add(&self, at: i64, app: &str, down: u64, up: u64) -> Result<()> {
        self.db.prepare_cached(
            "INSERT INTO usage VALUES(?1, ?2, ?3, ?4) ON CONFLICT(start, app) DO UPDATE SET down = down + ?3, up = up + ?4",
        ).and_then(|mut q| q.execute(params![at - at.rem_euclid(MINUTE), app, down as i64, up as i64])).map_err(text)?;
        self.db.execute("INSERT OR IGNORE INTO kv VALUES('since', ?1)", params![at.to_string()]).map_err(text)?;
        Ok(())
    }

    /// Records that traffic was being counted at `now`.
    pub fn mark_measured(&self, now: i64) -> Result<()> {
        // ticks are a second apart, so a longer silence starts a new period
        let extended = self.db.prepare_cached("UPDATE measured SET end = ?1 WHERE end BETWEEN ?1 - 10000 AND ?1")
            .and_then(|mut q| q.execute(params![now])).map_err(text)?;
        if extended == 0 {
            self.db.execute("INSERT OR IGNORE INTO measured VALUES(?1, ?1)", params![now]).map_err(text)?;
        }
        Ok(())
    }

    fn periods(&self, from: i64, to: i64) -> Result<Vec<(i64, i64)>> {
        let mut query = self.db.prepare_cached("SELECT start, end FROM measured WHERE end >= ?1 AND start < ?2 ORDER BY start").map_err(text)?;
        let rows = query.query_map(params![from, to], |r| Ok((r.get(0)?, r.get(1)?))).map_err(text)?;
        rows.collect::<std::result::Result<_, _>>().map_err(text)
    }

    pub fn usage(&self, range: &str, app: Option<&str>, now: i64) -> Result<Usage> {
        let starts = bucket_starts(range, now)?;
        let first = starts[0];
        // "today" shows all 24 hours; other ranges end with today's bucket
        let end = starts[starts.len() - 1] + if range == "today" { 3_600_000 } else { DAY + 3_600_000 };
        let mut buckets: Vec<Bucket> = starts.iter().map(|&start| Bucket { start, down: 0, up: 0, measured: false }).collect();
        let mut by_app: BTreeMap<String, Bytes> = BTreeMap::new();
        let mut total = Bytes::default();
        let mut query = self.db.prepare_cached(
            "SELECT start, app, down, up FROM usage WHERE start >= ?1 AND start < ?2 AND (?3 IS NULL OR app = ?3)",
        ).map_err(text)?;
        let rows = query.query_map(params![first, end, app], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, Bytes { down: r.get::<_, i64>(2)? as u64, up: r.get::<_, i64>(3)? as u64 }))
        }).map_err(text)?;
        for row in rows {
            let (start, id, bytes) = row.map_err(text)?;
            let index = starts.partition_point(|&s| s <= start) - 1;
            buckets[index].down += bytes.down;
            buckets[index].up += bytes.up;
            by_app.entry(id).or_default().add(bytes);
            total.add(bytes);
        }
        let periods = self.periods(first, end)?;
        for i in 0..buckets.len() {
            let (from, to) = (buckets[i].start, starts.get(i + 1).copied().unwrap_or(end));
            buckets[i].measured = periods.iter().any(|&(start, stop)| start < to && stop >= from);
        }
        let measured_since = periods.first().map(|p| p.0.max(first));
        let since = self.value("since")?.and_then(|v| v.parse().ok()).unwrap_or(now);
        Ok(Usage {
            range: range.to_string(),
            since: since.max(first),
            measured_since,
            total,
            buckets,
            by_app: by_app.into_iter().map(|(app_id, b)| AppBytes { app_id, down: b.down, up: b.up }).collect(),
        })
    }

    /// Folds minute rows older than two days into quarter hours.
    pub fn rollup(&self, now: i64) -> Result<()> {
        let before = (now - 2 * DAY) / QUARTER * QUARTER;
        let tx = self.db.unchecked_transaction().map_err(text)?;
        tx.execute_batch(&format!(
            "CREATE TEMP TABLE folded AS SELECT start - start % {QUARTER} AS start, app, SUM(down) AS down, SUM(up) AS up
               FROM usage WHERE start < {before} GROUP BY 1, 2;
             DELETE FROM usage WHERE start < {before};
             INSERT INTO usage SELECT * FROM folded;
             DROP TABLE folded;",
        )).map_err(text)?;
        tx.commit().map_err(text)
    }

    pub fn prune(&self, now: i64, days: u32) -> Result<()> {
        self.db.execute("DELETE FROM usage WHERE start < ?1", params![now - i64::from(days) * DAY]).map_err(text)?;
        self.db.execute("DELETE FROM measured WHERE end < ?1", params![now - i64::from(days) * DAY]).map_err(text)?;
        self.db.execute("DELETE FROM events WHERE at < ?1", params![now - i64::from(days) * DAY]).map_err(text)?;
        self.db.execute("DELETE FROM events WHERE rowid <= (SELECT MAX(rowid) FROM events) - 50000", []).map_err(text)?;
        Ok(())
    }

    pub fn clear(&self, now: i64) -> Result<()> {
        self.db.execute_batch("DELETE FROM usage; DELETE FROM apps; DELETE FROM measured; DELETE FROM events; PRAGMA wal_checkpoint(TRUNCATE);").map_err(text)?;
        self.set("since", &now.to_string())
    }

    /// Blocked programs are kept apart from history, so clearing it does not unblock them.
    pub fn set_blocked(&self, app: &AppInfo, blocked: bool) -> Result<()> {
        if blocked {
            self.db.execute("INSERT OR REPLACE INTO blocked VALUES(?1, ?2)", params![app.id, serde_json::to_string(app).map_err(text)?]).map_err(text)?;
        } else {
            self.db.execute("DELETE FROM blocked WHERE id = ?1", params![app.id]).map_err(text)?;
        }
        Ok(())
    }

    pub fn blocked(&self) -> Result<Vec<AppInfo>> { self.infos("SELECT info FROM blocked ORDER BY id") }

    pub fn lists(&self) -> Result<Vec<String>> {
        Ok(self.value("lists")?.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default())
    }

    pub fn set_lists(&self, ids: &[String]) -> Result<()> { self.set("lists", &serde_json::to_string(ids).map_err(text)?) }
    pub fn paused(&self) -> Result<bool> { Ok(self.value("paused")?.as_deref() == Some("1")) }
    pub fn set_paused(&self, paused: bool) -> Result<()> { self.set("paused", if paused { "1" } else { "0" }) }

    pub fn add_event(&self, event: &BlockEvent) -> Result<()> {
        self.db.execute("INSERT INTO events VALUES(?1, ?2, ?3, ?4, ?5)",
            params![event.at, event.app_id, event.host, event.reason, event.list_id]).map_err(text)?;
        Ok(())
    }

    pub fn events(&self, range: &str, now: i64) -> Result<Vec<BlockEvent>> {
        let first = bucket_starts(range, now)?[0];
        let mut query = self.db.prepare_cached(
            "SELECT at, app, host, reason, list FROM events WHERE at >= ?1 ORDER BY at DESC, rowid LIMIT 5000").map_err(text)?;
        let rows = query.query_map(params![first], |r| Ok(BlockEvent {
            at: r.get(0)?, app_id: r.get(1)?, host: r.get(2)?,
            reason: if r.get::<_, String>(3)? == "app" { "app" } else { "list" }, list_id: r.get(4)?,
        })).map_err(text)?;
        rows.collect::<std::result::Result<_, _>>().map_err(text)
    }

    pub fn row_count(&self) -> Result<i64> {
        self.db.query_row("SELECT COUNT(*) FROM usage", [], |r| r.get(0)).map_err(text)
    }

    pub fn settings(&self) -> Result<Settings> {
        Ok(self.value("settings")?.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default())
    }

    pub fn update_settings(&self, patch: &serde_json::Value) -> Result<()> {
        let mut current = serde_json::to_value(self.settings()?).map_err(text)?;
        let fields = patch.as_object().ok_or("Settings must be an object")?;
        for (key, value) in fields { current[key.as_str()] = value.clone(); }
        let checked: Settings = serde_json::from_value(current).map_err(|_| "That setting has the wrong kind of value")?;
        self.set("settings", &serde_json::to_string(&checked).map_err(text)?)
    }

    pub fn upsert_app(&self, app: &AppInfo) -> Result<()> {
        self.db.execute("INSERT OR REPLACE INTO apps VALUES(?1, ?2)", params![app.id, serde_json::to_string(app).map_err(text)?]).map_err(text)?;
        Ok(())
    }

    pub fn apps(&self) -> Result<Vec<AppInfo>> {
        self.infos("SELECT info FROM apps ORDER BY id")
    }

    fn infos(&self, sql: &str) -> Result<Vec<AppInfo>> {
        let mut query = self.db.prepare_cached(sql).map_err(text)?;
        let rows = query.query_map([], |r| r.get::<_, String>(0)).map_err(text)?;
        rows.map(|r| serde_json::from_str(&r.map_err(text)?).map_err(text)).collect()
    }

    fn value(&self, key: &str) -> Result<Option<String>> {
        self.db.query_row("SELECT value FROM kv WHERE key = ?1", params![key], |r| r.get(0)).optional().map_err(text)
    }

    fn set(&self, key: &str, value: &str) -> Result<()> {
        self.db.execute("INSERT OR REPLACE INTO kv VALUES(?1, ?2)", params![key, value]).map_err(text)?;
        Ok(())
    }
}

/// Start of each bar, on local clock boundaries.
fn bucket_starts(range: &str, now: i64) -> Result<Vec<i64>> {
    let today = Local.timestamp_millis_opt(now).single().ok_or("Bad time")?.date_naive();
    let midnight = |back: u64| {
        let date = today.checked_sub_days(Days::new(back)).ok_or("Bad date")?;
        // a clock change can skip midnight, so take the earliest time that exists
        Local.from_local_datetime(&date.and_time(NaiveTime::MIN)).earliest()
            .or_else(|| Local.from_local_datetime(&date.and_hms_opt(1, 0, 0)?).earliest())
            .map(|d| d.timestamp_millis()).ok_or_else(|| "Bad date".to_string())
    };
    let days = match range {
        "today" => { let start = midnight(0)?; return Ok((0..24).map(|h| start + h * 3_600_000).collect()); }
        "7d" => 7,
        "30d" => 30,
        "90d" => 90,
        _ => return Err("Use today, 7d, 30d or 90d".into()),
    };
    (0..days).rev().map(midnight).collect()
}
