use chrono::{Local, TimeZone};
use guard_engine::model::AppInfo;
use guard_engine::store::Store;

fn at(day: u32, hour: u32, min: u32) -> i64 { Local.with_ymd_and_hms(2026, 12, day, hour, min, 0).unwrap().timestamp_millis() }
const DAY: i64 = 86_400_000;

fn filled() -> Store {
    let s = Store::memory().unwrap();
    s.add(at(20, 9, 0), "old", 500, 50).unwrap();
    s.add(at(30, 23, 59), "a", 100, 10).unwrap();
    s.add(at(31, 0, 0), "a", 200, 20).unwrap();
    s.add(at(31, 14, 5), "b", 300, 30).unwrap();
    s.add(at(31, 14, 5), "b", 1, 1).unwrap();
    s
}

#[test]
fn today_has_24_hours_from_local_midnight() {
    let u = filled().usage("today", None, at(31, 15, 0)).unwrap();
    assert_eq!(u.buckets.len(), 24);
    assert_eq!(u.buckets[0].start, at(31, 0, 0));
    assert_eq!((u.buckets[0].down, u.buckets[14].down), (200, 301));
    assert_eq!((u.total.down, u.total.up), (501, 51));
}

#[test]
fn day_ranges_add_up() {
    let s = filled();
    for (range, n, down) in [("7d", 7, 601), ("30d", 30, 1101), ("90d", 90, 1101)] {
        let u = s.usage(range, None, at(31, 15, 0)).unwrap();
        assert_eq!(u.buckets.len(), n, "{range}");
        assert_eq!(u.total.down, down, "{range}");
        assert_eq!(u.buckets.iter().map(|b| b.down).sum::<u64>(), down);
        assert_eq!(u.by_app.iter().map(|a| a.down).sum::<u64>(), down);
    }
    assert_eq!(s.usage("7d", Some("a"), at(31, 15, 0)).unwrap().total.down, 300);
    assert!(s.usage("forever", None, at(31, 15, 0)).is_err());
}

#[test]
fn rollup_keeps_totals_and_hours() {
    let s = filled();
    s.add(at(20, 9, 1), "old", 7, 0).unwrap();
    s.rollup(at(31, 15, 0)).unwrap();
    s.rollup(at(31, 15, 0)).unwrap();
    assert_eq!(s.usage("30d", None, at(31, 15, 0)).unwrap().total.down, 1108);
    assert_eq!(s.row_count().unwrap(), 4);
}

#[test]
fn pruning_and_clearing() {
    let s = filled();
    s.prune(at(31, 15, 0), 5).unwrap();
    assert_eq!(s.usage("30d", None, at(31, 15, 0)).unwrap().total.down, 601);
    s.clear(at(31, 16, 0)).unwrap();
    let u = s.usage("30d", None, at(31, 16, 0)).unwrap();
    assert_eq!(u.total.down, 0);
    assert!(u.by_app.is_empty());
    assert_eq!(u.since, at(31, 16, 0));
}

#[test]
fn since_is_the_first_record() {
    let s = filled();
    assert_eq!(s.usage("90d", None, at(31, 15, 0)).unwrap().since, at(20, 9, 0));
    assert!(s.usage("7d", None, at(31, 15, 0)).unwrap().since >= at(31, 0, 0) - 6 * DAY);
}

#[test]
fn settings_and_programs_persist() {
    let s = Store::memory().unwrap();
    assert!(s.settings().unwrap().web_access);
    s.update_settings(&serde_json::json!({ "webAccess": false, "historyDays": 30 })).unwrap();
    let after = s.settings().unwrap();
    assert!(!after.web_access);
    assert_eq!((after.history_days, after.region.as_str()), (30, "IN"));
    assert!(s.update_settings(&serde_json::json!({ "historyDays": "many" })).is_err());
    let app = AppInfo { id: "a".into(), name: "A".into(), services: vec!["x".into()], system: true, ..Default::default() };
    s.upsert_app(&app).unwrap();
    s.upsert_app(&app).unwrap();
    assert_eq!(s.apps().unwrap(), vec![app]);
}
