//! The date helpers from `dist/garmin/common/DateUtils.js` (garmin-connect 1.6.2), checked
//! against a table Node produced in three process time zones, around DST changes.

use chrono::{DateTime, FixedOffset, Offset, TimeZone};
use chrono_tz::Tz;
use garmin_connect::clock::Clock;
use garmin_connect::dates::{calculate_time_difference, get_local_timestamp, to_date_string};
use serde_json::Value;

/// A process whose local time zone is `tz`.
struct TzClock(Tz);

impl Clock for TzClock {
    fn nonce(&self) -> String {
        "n".into()
    }
    fn timestamp(&self) -> u64 {
        0
    }
    fn now_ms(&self) -> i64 {
        0
    }
    fn offset_at(&self, ms: i64) -> FixedOffset {
        self.0.timestamp_millis_opt(ms).unwrap().offset().fix()
    }
}

fn table() -> Value {
    let p = format!("{}/tests/golden/dates.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn ms_of(iso: &str) -> i64 {
    DateTime::parse_from_rfc3339(iso)
        .unwrap()
        .timestamp_millis()
}

#[test]
fn to_date_string_is_the_local_calendar_date_in_every_process_zone() {
    let t = table();
    for run in t["runs"].as_array().unwrap() {
        let clock = TzClock(run["tz"].as_str().unwrap().parse().unwrap());
        for c in run["cases"].as_array().unwrap() {
            let iso = c["iso"].as_str().unwrap();
            assert_eq!(
                to_date_string(&clock, ms_of(iso)),
                c["date_string"].as_str().unwrap(),
                "TZ={} {iso}",
                run["tz"]
            );
        }
    }
}

#[test]
fn get_local_timestamp_is_the_wall_clock_of_the_zone_in_every_process_zone() {
    // Node's table in a UTC process is the wall clock of the target zone. The original shifts
    // it in any other process zone (the table has those values too); this crate does not, so
    // every process zone has to give the UTC process's answer.
    let t = table();
    let runs = t["runs"].as_array().unwrap();
    let utc = runs.iter().find(|r| r["tz"] == "UTC").unwrap();
    let mut checked = 0;
    for run in runs {
        let clock = TzClock(run["tz"].as_str().unwrap().parse().unwrap());
        for (c, base) in run["cases"]
            .as_array()
            .unwrap()
            .iter()
            .zip(utc["cases"].as_array().unwrap())
        {
            let iso = c["iso"].as_str().unwrap();
            assert_eq!(iso, base["iso"].as_str().unwrap());
            for z in run["zones"].as_array().unwrap() {
                let z = z.as_str().unwrap();
                let got = get_local_timestamp(&clock, ms_of(iso), z);
                let want = &base["local"][z];
                let ctx = format!("process TZ={} instant={iso} target={z}", run["tz"]);
                match (&got, want.get("ok"), want.get("error")) {
                    (Ok(g), Some(w), _) => assert_eq!(g, w.as_str().unwrap(), "{ctx}"),
                    (Err(g), _, Some(w)) => {
                        assert_eq!(format!("RangeError: {g}"), w.as_str().unwrap(), "{ctx}");
                    }
                    _ => panic!("{ctx}: got {got:?}, want {want}"),
                }
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 3 * 14 * 7);
}

#[test]
fn calculate_time_difference_floors_like_math_floor() {
    let t = table();
    for d in t["runs"][0]["diffs"].as_array().unwrap() {
        let (h, m) =
            calculate_time_difference(d["start"].as_f64().unwrap(), d["end"].as_f64().unwrap());
        assert_eq!(h, d["result"]["hours"].as_f64().unwrap(), "{d}");
        assert_eq!(m, d["result"]["minutes"].as_f64().unwrap(), "{d}");
    }
}
