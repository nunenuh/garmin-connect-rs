//! Real-account check of the extension writes, one family at a time, **with every change
//! reverted**. It needs the `unverified-writes` feature and an explicit confirmation, uses saved
//! tokens only (it never logs in), and prints only pass/fail and key names, never a value.
//!
//! ```sh
//! GARMIN_WRITES_OK=yes-revert-everything GARMIN_TOKEN_DIR=./tokens \
//!     cargo run --features unverified-writes --example writes_check -- <family>
//! cargo run --features unverified-writes --example writes_check -- cleanup   # replay the ledger
//! ```
//!
//! Every object it creates is first appended to a ledger outside the repository (default
//! `/tmp/garmin-writes-ledger.jsonl`, or `GARMIN_WRITES_LEDGER`), so `cleanup` can remove what a
//! crashed run left behind. Created objects carry the name `zz-gcrs-test`.

use chrono::{DateTime, Datelike, Duration, Utc};
use garmin_connect::{Credentials, GarminConnect};
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;

const MARKER: &str = "zz-gcrs-test";

fn ledger_path() -> PathBuf {
    std::env::var("GARMIN_WRITES_LEDGER").map_or_else(
        |_| PathBuf::from("/tmp/garmin-writes-ledger.jsonl"),
        PathBuf::from,
    )
}

/// Record a created object before anything else happens to it.
fn ledger(kind: &str, data: &Value) {
    let line = json!({ "kind": kind, "data": data });
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(ledger_path())
        .expect("open the ledger");
    writeln!(file, "{line}").expect("write the ledger");
    file.sync_all().expect("sync the ledger");
}

fn keys(v: &Value) -> String {
    match v {
        Value::Object(m) => m.keys().cloned().collect::<Vec<_>>().join(","),
        Value::Array(a) => format!("list of {}", a.len()),
        Value::String(s) if s.is_empty() => "empty".into(),
        other => kind(other).to_owned(),
    }
}

fn kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "list",
        Value::Object(_) => "object",
    }
}

/// Find an object whose `key` equals `id` anywhere in `v`.
fn find<'a>(v: &'a Value, key: &str, id: &Value) -> Option<&'a Value> {
    match v {
        Value::Object(m) => {
            if m.get(key) == Some(id) {
                return Some(v);
            }
            m.values().find_map(|x| find(x, key, id))
        }
        Value::Array(a) => a.iter().find_map(|x| find(x, key, id)),
        _ => None,
    }
}

struct Run {
    failed: bool,
}

impl Run {
    fn check(&mut self, name: &str, ok: bool) {
        println!("{} {name}", if ok { "ok  " } else { "FAIL" });
        self.failed |= !ok;
    }
    fn result<T>(&mut self, name: &str, r: &garmin_connect::Result<T>) {
        match r {
            Ok(_) => println!("ok   {name}"),
            Err(e) => {
                let text: String = e.to_string().chars().take(160).collect();
                println!("FAIL {name}: {text}");
                self.failed = true;
            }
        }
    }
}

async fn calendar_note(gc: &GarminConnect, run: &mut Run) {
    let day: DateTime<Utc> = Utc::now() + Duration::days(400);
    let (year, mon) = (day.year(), day.month());
    let before = gc.get_calendar_month(year, mon).await;
    run.result("calendar month read (before)", &before);
    let created = gc
        .create_calendar_note(day, MARKER, "created by writes_check, reverted at once")
        .await;
    run.result("create_calendar_note", &created);
    let Ok(created) = created else { return };
    println!("     answer: {}", keys(&created));
    let Some(id) = created.get("id").cloned() else {
        run.check("the answer holds an id", false);
        return;
    };
    ledger("calendar_note", &json!({ "id": id }));
    let id_n = id.as_u64().unwrap_or(0);
    let seen = gc
        .get_calendar_month(year, mon)
        .await
        .ok()
        .and_then(|m| find(&m, "id", &id).cloned());
    run.check("note is in the calendar after create", seen.is_some());
    let updated = gc
        .update_calendar_note(id_n, day, &format!("{MARKER}-2"), "changed")
        .await;
    run.result("update_calendar_note", &updated);
    let renamed = gc
        .get_calendar_month(year, mon)
        .await
        .ok()
        .and_then(|m| find(&m, "id", &id).cloned())
        .is_some_and(|n| format!("{n}").contains(&format!("{MARKER}-2")));
    run.check("note shows the new name after update", renamed);
    let deleted = gc.delete_calendar_note(id_n).await;
    run.result("delete_calendar_note", &deleted);
    let gone = gc
        .get_calendar_month(year, mon)
        .await
        .ok()
        .is_some_and(|m| find(&m, "id", &id).is_none());
    run.check("note is gone after delete", gone);
    let after = gc.get_calendar_month(year, mon).await;
    run.check(
        "calendar month is as before",
        before.ok().zip(after.ok()).is_some_and(|(b, a)| b == a),
    );
}

async fn workout(gc: &GarminConnect, run: &mut Run) {
    let day: DateTime<Utc> = Utc::now() + Duration::days(400);
    let next = day + Duration::days(1);
    let in_calendar = |m: &garmin_connect::Result<Value>, id: &Value| {
        m.as_ref().ok().is_some_and(|m| find(m, "id", id).is_some())
    };
    let before = gc.get_calendar_month(day.year(), day.month()).await;
    let before_next = gc.get_calendar_month(next.year(), next.month()).await;
    run.result("calendar read (before)", &before);
    let added = gc
        .add_running_workout(MARKER, 1000.0, "created by writes_check, deleted at once")
        .await;
    run.result("add_running_workout", &added);
    let Ok(added) = added else { return };
    let Some(workout_id) = added.get("workoutId").cloned() else {
        run.check("the answer holds a workoutId", false);
        return;
    };
    ledger("workout", &json!({ "workoutId": workout_id }));
    let wid = workout_id.to_string().trim_matches('"').to_owned();
    let wid_n: u64 = wid.parse().unwrap_or(0);
    let scheduled = gc.schedule_workout(wid_n, day).await;
    run.result("schedule_workout", &scheduled);
    let Ok(scheduled) = scheduled else {
        let _ = gc.delete_workout(&wid).await;
        return;
    };
    println!("     answer: {}", keys(&scheduled));
    let sid = scheduled
        .get("workoutScheduleId")
        .or_else(|| scheduled.get("id"))
        .cloned();
    let Some(sid) = sid else {
        run.check("the answer holds the scheduled id", false);
        let _ = gc.delete_workout(&wid).await;
        return;
    };
    ledger("scheduled_workout", &json!({ "id": sid }));
    let sid_n = sid.as_u64().unwrap_or(0);
    let month = gc.get_calendar_month(day.year(), day.month()).await;
    run.check(
        "scheduled workout is in the calendar",
        in_calendar(&month, &sid),
    );
    let moved = gc.move_calendar_item("workout", sid_n, next, None).await;
    run.result("move_calendar_item", &moved);
    let month = gc.get_calendar_month(next.year(), next.month()).await;
    let there = month
        .as_ref()
        .ok()
        .and_then(|m| find(m, "id", &sid))
        .is_some_and(|i| format!("{i}").contains(&next.format("%Y-%m-%d").to_string()));
    run.check("workout is on the new day after the move", there);
    let un = gc.unschedule_workout(sid_n).await;
    run.result("unschedule_workout", &un);
    let month = gc.get_calendar_month(next.year(), next.month()).await;
    run.check(
        "scheduled workout is gone after unschedule",
        !in_calendar(&month, &sid),
    );
    let del = gc.delete_workout(&wid).await;
    run.result("delete_workout", &del);
    let list = gc.get_workouts(Some(0), Some(100)).await;
    let listed = list
        .as_ref()
        .ok()
        .is_some_and(|l| find(l, "workoutId", &workout_id).is_some());
    run.check("workout is gone from the workout list", !listed);
    let after = gc.get_calendar_month(day.year(), day.month()).await;
    let after_next = gc.get_calendar_month(next.year(), next.month()).await;
    run.check(
        "calendar is as before",
        before.ok().zip(after.ok()).is_some_and(|(b, a)| b == a)
            && before_next
                .ok()
                .zip(after_next.ok())
                .is_some_and(|(b, a)| b == a),
    );
}

async fn gear(gc: &GarminConnect, run: &mut Run) {
    let before = gc.get_gear_list_v2(0, 200).await;
    run.result("get_gear_list_v2 (before)", &before);
    let new = garmin_connect::NewGear::new("SHOES", "zz", "zz", MARKER, Utc::now());
    let created = gc.create_gear(&new).await;
    run.result("create_gear", &created);
    let Ok(created) = created else { return };
    println!("     answer: {}", keys(&created));
    let Some(uuid) = created
        .get("uuid")
        .and_then(Value::as_str)
        .map(str::to_owned)
    else {
        run.check("the answer holds a uuid", false);
        return;
    };
    ledger("gear", &json!({ "uuid": uuid }));
    let id = json!(uuid);
    let seen = gc
        .get_gear_list_v2(0, 200)
        .await
        .ok()
        .is_some_and(|l| find(&l, "uuid", &id).is_some());
    run.check("gear is in the v2 list after create", seen);
    let details = gc.get_gear_details_v2(&uuid).await;
    run.result("get_gear_details_v2", &details);
    let edit = garmin_connect::GearEdit::new()
        .name(format!("{MARKER}-2"))
        .notes("changed");
    let edited = gc.update_gear(&uuid, &edit).await;
    run.result("update_gear", &edited);
    let d = gc
        .get_gear_details_v2(&uuid)
        .await
        .map(|d| d.to_string())
        .unwrap_or_default();
    run.check(
        "gear shows the new name and notes",
        d.contains(&format!("{MARKER}-2")) && d.contains("changed"),
    );
    let cleared = gc
        .update_gear(&uuid, &garmin_connect::GearEdit::new().notes(""))
        .await;
    run.result("update_gear with empty notes (clears them)", &cleared);
    let d = gc
        .get_gear_details_v2(&uuid)
        .await
        .map(|d| d.to_string())
        .unwrap_or_default();
    run.check("the notes are gone after clearing", !d.contains("changed"));
    // default for an activity type, through the v2 edit
    let plain = uuid.to_lowercase().replace('-', "");
    let defaults_before = gc.get_gear_defaults().await;
    let mine = |d: &Value| {
        d.to_string()
            .to_lowercase()
            .replace('-', "")
            .contains(&plain)
    };
    run.check(
        "the new gear is not a default yet",
        defaults_before.as_ref().is_ok_and(|d| !mine(d)),
    );
    // a type nobody has a default for, so that no existing default is displaced
    let taken: String = defaults_before
        .as_ref()
        .map(|d| d.to_string())
        .unwrap_or_default();
    let types = gc.get_activity_types().await.unwrap_or(Value::Null);
    let mut shown = false;
    let mut accepted = None;
    for key in [
        "HIKING",
        "WALKING",
        "TRAIL_RUNNING",
        "TREADMILL_RUNNING",
        "INDOOR_CYCLING",
    ] {
        let pk = matching(&types, &|o| {
            o["typeKey"]
                .as_str()
                .is_some_and(|k| k.eq_ignore_ascii_case(key))
        })
        .first()
        .and_then(|o| o["typeId"].as_i64());
        if pk.is_some_and(|pk| taken.contains(&format!("\"activityTypePk\":{pk}"))) {
            println!("     {key} already has a default: skipped");
            continue;
        }
        let edit = garmin_connect::GearEdit::new().activity_type_keys([key.to_lowercase()]);
        let r = gc.update_gear(&uuid, &edit).await;
        if let Err(e) = &r {
            println!(
                "     {key}: {}",
                e.to_string().chars().take(160).collect::<String>()
            );
            continue;
        }
        run.result("update_gear with activity_type_keys", &r);
        accepted = Some(key);
        break;
    }
    run.check("a gear activity type key was accepted", accepted.is_some());
    for _ in 0..6 {
        shown = gc.get_gear_defaults().await.is_ok_and(|d| mine(&d));
        if shown {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    }
    run.check("the gear is a default in get_gear_defaults", shown);
    let edit = garmin_connect::GearEdit::new().activity_type_keys(Vec::<String>::new());
    let r = gc.update_gear(&uuid, &edit).await;
    run.result("update_gear with no activity types", &r);
    let mut gone = false;
    for _ in 0..6 {
        gone = gc.get_gear_defaults().await.is_ok_and(|d| !mine(&d));
        if gone {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    }
    run.check("the gear is no longer a default", gone);
    run.check(
        "gear defaults are as before",
        defaults_before
            .ok()
            .zip(gc.get_gear_defaults().await.ok())
            .is_some_and(|(b, a)| canon(&b) == canon(&a)),
    );
    let retired = gc
        .set_gear_status(&uuid, garmin_connect::GearStatus::Retired)
        .await;
    run.result("set_gear_status retired", &retired);
    let d = gc
        .get_gear_details_v2(&uuid)
        .await
        .map(|d| d.to_string().to_lowercase())
        .unwrap_or_default();
    run.check("gear reads as retired", d.contains("retired"));
    let active = gc
        .set_gear_status(&uuid, garmin_connect::GearStatus::Active)
        .await;
    run.result("set_gear_status active", &active);
    let deleted = gc.delete_gear(&uuid).await;
    run.result("delete_gear", &deleted);
    let after = gc.get_gear_list_v2(0, 200).await;
    let gone = after
        .as_ref()
        .ok()
        .is_some_and(|l| find(l, "uuid", &id).is_none());
    run.check("gear is gone from the v2 list after delete", gone);
    run.check(
        "gear list is as before",
        before.ok().zip(after.ok()).is_some_and(|(b, a)| b == a),
    );
}

const GPX: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<gpx version="1.1" creator="writes_check" xmlns="http://www.topografix.com/GPX/1/1">
  <trk><name>zz-gcrs-test</name><trkseg>
    <trkpt lat="52.5200" lon="13.4050"><ele>34</ele></trkpt>
    <trkpt lat="52.5210" lon="13.4060"><ele>35</ele></trkpt>
    <trkpt lat="52.5220" lon="13.4070"><ele>36</ele></trkpt>
    <trkpt lat="52.5230" lon="13.4080"><ele>35</ele></trkpt>
  </trkseg></trk>
</gpx>
"#;

async fn course(gc: &GarminConnect, run: &mut Run) {
    let before = gc.get_courses().await;
    let before_fav = gc.get_course_favorites().await;
    run.result("get_courses (before)", &before);
    // a GPS activity to turn into a course
    let list = gc.get_activities(Some(0), Some(30), None, None).await;
    let gps = list.ok().and_then(|l| {
        l.as_array()?
            .iter()
            .find(|a| a["hasPolyline"] == json!(true))
            .and_then(|a| a["activityId"].as_u64())
    });
    run.check("a recent activity with a GPS track exists", gps.is_some());
    let Some(gps) = gps else { return };
    let converted = gc.convert_activity_to_course(gps).await;
    run.result("convert_activity_to_course", &converted);
    let Ok(mut converted) = converted else { return };
    converted["courseName"] = json!(MARKER);
    let created = gc.create_course(&converted).await;
    run.result("create_course", &created);
    let Ok(created) = created else { return };
    println!("     answer: {}", keys(&created));
    let Some(course_id) = created.get("courseId").cloned() else {
        run.check("the answer holds a courseId", false);
        return;
    };
    ledger("course", &json!({ "id": course_id }));
    let cid = course_id.as_u64().unwrap_or(0);
    let listed = gc
        .get_courses()
        .await
        .ok()
        .is_some_and(|l| find(&l, "courseId", &course_id).is_some());
    run.check("course is in the course list after create", listed);
    let mut changed = created.clone();
    changed["courseName"] = json!(format!("{MARKER}-2"));
    let updated = gc.update_course(cid, &changed).await;
    run.result("update_course", &updated);
    let name = gc
        .get_course(cid)
        .await
        .map(|c| c.to_string())
        .unwrap_or_default();
    run.check(
        "course shows the new name",
        name.contains(&format!("{MARKER}-2")),
    );
    let fav = gc.set_course_favorite(cid, true).await;
    run.result("set_course_favorite true", &fav);
    let is_fav = gc
        .get_course_favorites()
        .await
        .ok()
        .is_some_and(|l| find(&l, "courseId", &course_id).is_some());
    run.check("course is among the favourites", is_fav);
    let unfav = gc.set_course_favorite(cid, false).await;
    run.result("set_course_favorite false", &unfav);
    let is_fav = gc
        .get_course_favorites()
        .await
        .ok()
        .is_some_and(|l| find(&l, "courseId", &course_id).is_some());
    run.check("course is no longer a favourite", !is_fav);
    let del = gc.delete_course(cid).await;
    run.result("delete_course", &del);
    let listed = gc
        .get_courses()
        .await
        .ok()
        .is_some_and(|l| find(&l, "courseId", &course_id).is_some());
    run.check("course is gone after delete", !listed);
    // a GPX import
    let path = std::env::temp_dir().join("zz-gcrs-test.gpx");
    std::fs::write(&path, GPX).expect("write the gpx");
    let imported = gc.import_course(&path).await;
    run.result("import_course (gpx)", &imported);
    if let Ok(mut imported) = imported {
        // the import answers with an unsaved draft: no courseId yet
        run.check(
            "the import answer is a draft (courseId is null)",
            imported["courseId"].is_null(),
        );
        imported["courseName"] = json!(MARKER);
        // a draft carries no privacy: 2 = private
        imported["rulePK"] = json!(2);
        imported["activityTypePk"] = converted["activityTypePk"].clone();
        imported["sourceTypeId"] = converted["sourceTypeId"].clone();
        imported["startPoint"] = imported["geoPoints"][0].clone();
        let saved = gc.create_course(&imported).await;
        if let Err(e) = &saved {
            println!("     full error: {e}");
            let nulls: Vec<_> = imported
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(_, v)| v.is_null())
                .map(|(k, _)| k.as_str())
                .collect();
            println!("     null keys in draft: {}", nulls.join(","));
        }
        run.result("create_course from the imported draft", &saved);
        if let Ok(saved) = saved {
            if let Some(id) = saved.get("courseId").filter(|v| !v.is_null()).cloned() {
                ledger("course", &json!({ "id": id }));
                let gone = gc.delete_course(id.as_u64().unwrap_or(0)).await;
                run.result("delete the saved imported course", &gone);
            } else {
                run.check("the saved course has a courseId", false);
            }
        }
    }
    let _ = std::fs::remove_file(&path);
    let after = gc.get_courses().await;
    let after_fav = gc.get_course_favorites().await;
    run.check(
        "courses and favourites are as before",
        before.ok().zip(after.ok()).is_some_and(|(b, a)| b == a)
            && before_fav
                .ok()
                .zip(after_fav.ok())
                .is_some_and(|(b, a)| b == a),
    );
}

/// Every object (at any depth) for which `want` holds.
fn walk<'a>(v: &'a Value, want: &dyn Fn(&Value) -> bool, out: &mut Vec<&'a Value>) {
    if want(v) {
        out.push(v);
    }
    match v {
        Value::Object(m) => m.values().for_each(|c| walk(c, want, out)),
        Value::Array(a) => a.iter().for_each(|c| walk(c, want, out)),
        _ => {}
    }
}

fn matching<'a>(v: &'a Value, want: &dyn Fn(&Value) -> bool) -> Vec<&'a Value> {
    let mut out = Vec::new();
    walk(v, want, &mut out);
    out
}

/// Paths (never values) where two documents differ.
fn diff_paths(a: &Value, b: &Value, at: &str, out: &mut Vec<String>) {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for k in x.keys().chain(y.keys().filter(|k| !x.contains_key(*k))) {
                let path = format!("{at}/{k}");
                match (x.get(k), y.get(k)) {
                    (Some(l), Some(r)) => diff_paths(l, r, &path, out),
                    _ => out.push(path),
                }
            }
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            for (i, (l, r)) in x.iter().zip(y).enumerate() {
                diff_paths(l, r, &format!("{at}[{i}]"), out);
            }
        }
        _ if a != b => out.push(at.to_owned()),
        _ => {}
    }
}

/// A copy with every list sorted, for reads whose lists come back in no fixed order.
fn canon(v: &Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(m.iter().map(|(k, x)| (k.clone(), canon(x))).collect()),
        Value::Array(a) => {
            let mut items: Vec<Value> = a.iter().map(canon).collect();
            items.sort_by_key(ToString::to_string);
            Value::Array(items)
        }
        other => other.clone(),
    }
}

const ZONE: &str = "Asia/Jakarta";

async fn body(gc: &GarminConnect, run: &mut Run) {
    let from = Utc::now() - Duration::days(1);
    let to = Utc::now() + Duration::days(1);
    // weigh-in: 61.37 kg is 61370 g in Garmin's records
    let before_w = gc.get_weigh_ins(from, Some(to)).await;
    run.result("get_weigh_ins (before)", &before_w);
    let is_w = |o: &Value| o["samplePk"].is_number() && o["weight"].as_f64() == Some(61370.0);
    let pre = before_w.as_ref().map_or(0, |v| matching(v, &is_w).len());
    run.check("no weigh-in of 61.37 kg exists yet", pre == 0);
    if pre == 0 {
        let added = gc
            .add_weigh_in(61.37, garmin_connect::WeightUnit::Kilograms, None, ZONE)
            .await;
        run.result("add_weigh_in", &added);
        if let Ok(answer) = &added {
            println!("     answer: {}", keys(answer));
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            let after = gc.get_weigh_ins(from, Some(to)).await;
            let pk = after.as_ref().ok().and_then(|v| {
                matching(v, &is_w)
                    .first()
                    .and_then(|o| o["samplePk"].as_u64())
            });
            run.check(
                "the weigh-in shows in the read-back with a samplePk",
                pk.is_some(),
            );
            if let Some(pk) = pk {
                ledger("weigh_in", &json!({ "id": pk }));
                let del = gc.delete_weigh_in(pk, Utc::now(), ZONE).await;
                run.result("delete_weigh_in", &del);
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        let after = gc.get_weigh_ins(from, Some(to)).await;
        let left = after.as_ref().map_or(1, |v| matching(v, &is_w).len());
        run.check("the weigh-in is gone after delete", left == 0);
        run.check(
            "weigh-ins are as before",
            before_w.ok().zip(after.ok()).is_some_and(|(b, a)| b == a),
        );
    }
    // blood pressure: 119/79, pulse 61
    let before_b = gc.get_blood_pressure(from, Some(to)).await;
    run.result("get_blood_pressure (before)", &before_b);
    let is_b = |o: &Value| {
        o["systolic"].as_u64() == Some(119)
            && o["diastolic"].as_u64() == Some(79)
            && o["version"].is_number()
    };
    let pre = before_b.as_ref().map_or(0, |v| matching(v, &is_b).len());
    run.check("no 119/79 reading exists yet", pre == 0);
    if pre == 0 {
        let added = gc
            .set_blood_pressure(119, 79, Some(61), None, ZONE, MARKER)
            .await;
        run.result("set_blood_pressure", &added);
        if let Ok(answer) = &added {
            println!("     answer: {}", keys(answer));
        }
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        let mid = gc.get_blood_pressure(from, Some(to)).await;
        let entry = mid
            .as_ref()
            .ok()
            .and_then(|v| matching(v, &is_b).first().map(|o| (*o).clone()));
        run.check("the reading shows in the read-back", entry.is_some());
        if let Some(entry) = entry {
            let version = entry["version"].as_u64().unwrap_or(0);
            ledger("blood_pressure", &json!({ "id": version }));
            let upd = gc
                .update_blood_pressure(&entry, &format!("{MARKER}-2"))
                .await;
            run.result("update_blood_pressure", &upd);
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            let again = gc.get_blood_pressure(from, Some(to)).await;
            let noted = again
                .as_ref()
                .map(|v| v.to_string().contains(&format!("{MARKER}-2")))
                .unwrap_or(false);
            run.check("the new note is in the read-back", noted);
            let version = again
                .as_ref()
                .ok()
                .and_then(|v| {
                    matching(v, &is_b)
                        .first()
                        .and_then(|o| o["version"].as_u64())
                })
                .unwrap_or(version);
            let del = gc.delete_blood_pressure(version, Utc::now(), ZONE).await;
            run.result("delete_blood_pressure", &del);
        }
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        let after = gc.get_blood_pressure(from, Some(to)).await;
        let left = after.as_ref().map_or(1, |v| matching(v, &is_b).len());
        run.check("the reading is gone after delete", left == 0);
        run.check(
            "blood pressure is as before",
            before_b.ok().zip(after.ok()).is_some_and(|(b, a)| b == a),
        );
    }
}

async fn sleep(gc: &GarminConnect, run: &mut Run) {
    // a stable past day for the note
    let day = Utc::now() - Duration::days(3);
    let before = gc.get_sleep_data(Some(day)).await;
    run.result("get_sleep_data (before)", &before);
    let had = before
        .as_ref()
        .is_ok_and(|v| v.to_string().contains(MARKER));
    run.check("the day has no test note yet", !had);
    let set = gc.set_sleep_note(day, MARKER).await;
    run.result("set_sleep_note", &set);
    if let Ok(answer) = &set {
        ledger("sleep_note", &json!({ "day": day.to_rfc3339() }));
        println!("     answer: {}", keys(answer));
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        let mid = gc.get_sleep_data(Some(day)).await;
        let seen = mid.as_ref().is_ok_and(|v| v.to_string().contains(MARKER));
        run.check("the note shows in the sleep data", seen);
        let del = gc.delete_sleep_note(day).await;
        run.result("delete_sleep_note", &del);
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        let after = gc.get_sleep_data(Some(day)).await;
        let gone = after
            .as_ref()
            .is_ok_and(|v| !v.to_string().contains(MARKER));
        run.check("the note is gone after delete", gone);
        run.check(
            "sleep data is as before",
            before.ok().zip(after.ok()).is_some_and(|(b, a)| b == a),
        );
    }
    // a nap that ended a minute ago, ten minutes long, then moved, then deleted
    let now = Utc::now();
    let whole = |t: DateTime<Utc>| DateTime::from_timestamp(t.timestamp(), 0).unwrap_or(t);
    let end = whole(now - Duration::minutes(1));
    let start = end - Duration::minutes(10);
    let before = gc.get_naps(Some(now)).await;
    run.result("get_naps (before)", &before);
    let added = gc.add_nap(start, end, ZONE).await;
    run.result("add_nap", &added);
    if let Ok(answer) = &added {
        println!("     answer: {}", keys(answer));
        ledger("nap", &json!({ "id": start.timestamp() }));
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        let mid = gc.get_naps(Some(now)).await;
        run.check(
            "the nap shows in get_naps",
            mid.as_ref()
                .is_ok_and(|v| v != before.as_ref().unwrap_or(&Value::Null)),
        );
        let moved = gc
            .set_nap_window(now, start, start - Duration::minutes(5), end, ZONE)
            .await;
        run.result("set_nap_window", &moved);
        let new_start = if moved.is_ok() {
            start - Duration::minutes(5)
        } else {
            start
        };
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        let del = gc.delete_nap(now, new_start, ZONE).await;
        run.result("delete_nap", &del);
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        let after = gc.get_naps(Some(now)).await;
        run.check(
            "naps are as before",
            before.ok().zip(after.ok()).is_some_and(|(b, a)| b == a),
        );
    }
}

const PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0,
    0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 218, 99, 100, 96, 248, 95, 15, 0, 2,
    135, 1, 128, 235, 71, 186, 146, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

async fn goal(gc: &GarminConnect, run: &mut Run) {
    let day = Utc::now();
    let before = gc.get_steps_goal(Some(day)).await;
    run.result("get_steps_goal (before)", &before);
    println!(
        "     goal shape: {}",
        before.as_ref().map(keys).unwrap_or_default()
    );
    let set = gc.set_steps_goal(Some(7777), Some(day)).await;
    run.result("set_steps_goal 7777", &set);
    let mid = gc.get_steps_goal(Some(day)).await;
    run.check(
        "the read-back shows 7777",
        mid.as_ref().is_ok_and(|v| v.to_string().contains("7777")),
    );
    // back to the device's automatic goal; the comparison below says whether that was the start
    let back = gc.set_steps_goal(None, Some(day)).await;
    run.result("set_steps_goal back to automatic", &back);
    let after = gc.get_steps_goal(Some(day)).await;
    run.check(
        "steps goal is as before",
        before.ok().zip(after.ok()).is_some_and(|(b, a)| b == a),
    );
}

async fn activity(gc: &GarminConnect, run: &mut Run) {
    let start = (Utc::now() - Duration::days(2))
        .format("%Y-%m-%dT10:00:00.0")
        .to_string();
    let created = gc
        .create_manual_activity(&start, ZONE, "walking", 1.0, 10, MARKER)
        .await;
    run.result("create_manual_activity", &created);
    let Ok(created) = created else { return };
    println!("     answer: {}", keys(&created));
    let Some(id) = created["activityId"].as_u64() else {
        run.check("the answer holds an activityId", false);
        return;
    };
    ledger("activity", &json!({ "id": id }));
    let got = gc
        .get_activity(id)
        .await
        .map(|a| a.to_string())
        .unwrap_or_default();
    run.check(
        "the activity reads back with its name",
        got.contains(MARKER),
    );
    let r = gc.set_activity_name(id, &format!("{MARKER}-2")).await;
    run.result("set_activity_name", &r);
    let r = gc.set_activity_description(id, "zz-gcrs-desc").await;
    run.result("set_activity_description", &r);
    let r = gc.set_activity_favorite(id, true).await;
    run.result("set_activity_favorite true", &r);
    let got = gc
        .get_activity(id)
        .await
        .map(|a| a.to_string())
        .unwrap_or_default();
    run.check(
        "the new name reads back",
        got.contains(&format!("{MARKER}-2")),
    );
    run.check("the description reads back", got.contains("zz-gcrs-desc"));
    let r = gc.set_activity_favorite(id, false).await;
    run.result("set_activity_favorite false", &r);
    let types = gc.get_activity_types().await.unwrap_or(Value::Null);
    let t = matching(&types, &|o| o["typeKey"] == json!("hiking"))
        .first()
        .map(|o| (*o).clone());
    run.check("get_activity_types lists hiking", t.is_some());
    if let Some(t) = t {
        let r = gc
            .set_activity_type(
                id,
                t["typeId"].as_i64().unwrap_or(0),
                "hiking",
                t["parentTypeId"].as_i64().unwrap_or(0),
            )
            .await;
        run.result("set_activity_type hiking", &r);
        let got = gc
            .get_activity(id)
            .await
            .map(|a| a.to_string())
            .unwrap_or_default();
        run.check(
            "the type reads back",
            got.contains("\"typeKey\":\"hiking\""),
        );
    }
    let r = gc
        .update_activity(id, &json!({ "activityName": format!("{MARKER}-3") }))
        .await;
    run.result("update_activity", &r);
    let got = gc
        .get_activity(id)
        .await
        .map(|a| a.to_string())
        .unwrap_or_default();
    run.check(
        "update_activity name reads back",
        got.contains(&format!("{MARKER}-3")),
    );
    // a photo
    let path = std::env::temp_dir().join("zz-gcrs-test.png");
    std::fs::write(&path, PNG).expect("write the png");
    let img = gc.upload_activity_image(id, &path).await;
    run.result("upload_activity_image", &img);
    let _ = std::fs::remove_file(&path);
    if let Ok(img) = img {
        println!("     answer: {}", keys(&img));
        let image_id = img["imageId"].as_str().map(str::to_owned);
        if let Some(i) = &image_id {
            let shape: String = i
                .chars()
                .map(|c| {
                    if c.is_ascii_digit() {
                        '9'
                    } else if c.is_ascii_hexdigit() {
                        'x'
                    } else if c.is_ascii_alphabetic() {
                        'a'
                    } else {
                        c
                    }
                })
                .collect();
            println!("     imageId shape: {shape}");
        }
        run.check("the answer holds an imageId", image_id.is_some());
        if let Some(image_id) = image_id {
            let r = gc.delete_activity_image(id, &image_id).await;
            run.result("delete_activity_image", &r);
        }
    }
    // gear on the activity
    let new =
        garmin_connect::NewGear::new("SHOES", "zz", "zz", MARKER, Utc::now() - Duration::days(10));
    let gear = gc.create_gear(&new).await;
    run.result("create_gear for the link", &gear);
    if let Ok(gear) = gear {
        if let Some(uuid) = gear["uuid"].as_str().map(str::to_owned) {
            ledger("gear", &json!({ "uuid": uuid }));
            let r = gc.add_gear_to_activity(&uuid, id).await;
            run.result("add_gear_to_activity", &r);
            // Garmin answers this uuid without dashes, in upper case, and the read-back can lag
            let mine = uuid.to_lowercase().replace('-', "");
            let listed = |g: &Value| {
                g.to_string()
                    .to_lowercase()
                    .replace('-', "")
                    .contains(&mine)
            };
            let mut on = false;
            for _ in 0..8 {
                on = gc.get_activity_gear(id).await.is_ok_and(|g| listed(&g));
                if on {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            }
            run.check("the gear is on the activity (read-back can lag)", on);
            let r = gc.remove_gear_from_activity(&uuid, id).await;
            run.result("remove_gear_from_activity", &r);
            let mut on = true;
            for _ in 0..8 {
                on = gc.get_activity_gear(id).await.map_or(true, |g| listed(&g));
                if !on {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            }
            run.check("the gear is off the activity", !on);
            let r = gc.delete_gear(&uuid).await;
            run.result("delete_gear", &r);
        }
    }
    let del = gc.delete_activity(id).await;
    run.result("delete_activity", &del);
    let gone = gc.get_activity(id).await.is_err();
    run.check("the activity is gone after delete", gone);
}

async fn misc(gc: &GarminConnect, run: &mut Run) {
    // a manual activity from a full object
    let start = (Utc::now() - Duration::days(2))
        .format("%Y-%m-%dT11:00:00.0")
        .to_string();
    let payload = json!({
        "activityTypeDTO": {"typeKey": "walking"},
        "accessControlRuleDTO": {"typeId": 2, "typeKey": "private"},
        "timeZoneUnitDTO": {"unitKey": ZONE},
        "activityName": MARKER,
        "metadataDTO": {"autoCalcCalories": true},
        "summaryDTO": {"startTimeLocal": start, "distance": 1000.0, "duration": 600},
    });
    let made = gc.create_manual_activity_from_json(&payload).await;
    run.result("create_manual_activity_from_json", &made);
    if let Some(id) = made.ok().and_then(|a| a["activityId"].as_u64()) {
        ledger("activity", &json!({ "id": id }));
        let got = gc
            .get_activity(id)
            .await
            .map(|a| a.to_string())
            .unwrap_or_default();
        run.check(
            "the JSON activity reads back with its name",
            got.contains(MARKER),
        );
        let del = gc.delete_activity(id).await;
        run.result("delete the JSON activity", &del);
        run.check(
            "the JSON activity is gone",
            gc.get_activity(id).await.is_err(),
        );
    }
    // devices: a same-value rewrite, and the setters only when they cannot change anything
    let devices = gc.get_devices().await;
    run.result("get_devices", &devices);
    let list = devices
        .ok()
        .and_then(|d| d.as_array().cloned())
        .unwrap_or_default();
    println!("     devices on the account: {}", list.len());
    if let Some(id) = list.first().and_then(|d| d["deviceId"].as_u64()) {
        let before = gc.get_device_settings(id).await;
        // is the read itself stable? two reads with nothing written between them
        if let (Ok(x), Ok(y)) = (&before, &gc.get_device_settings(id).await) {
            let mut d = Vec::new();
            diff_paths(x, y, "", &mut d);
            println!("     two plain reads differ at {} paths", d.len());
        }
        run.result("get_device_settings (before)", &before);
        if let Ok(before) = &before {
            let group = before.as_object().and_then(|m| {
                m.iter()
                    .find(|(_, v)| v.is_object())
                    .map(|(k, v)| (k.clone(), v.clone()))
            });
            if let Some((key, value)) = group {
                println!("     rewriting the settings group: {key}");
                let r = gc.update_device_settings(id, &json!({ key: value })).await;
                run.result("update_device_settings (same values)", &r);
                let after = gc.get_device_settings(id).await;
                run.check(
                    "device settings are as before (lists compared without order)",
                    after.is_ok_and(|a| canon(&a) == canon(before)),
                );
            }
        }
        if list.len() == 1 {
            let pb = gc.get_primary_training_device().await;
            let r = gc.set_primary_training_device(id).await;
            run.result("set_primary_training_device (the only device)", &r);
            let r = gc.set_primary_activity_tracker(id).await;
            run.result("set_primary_activity_tracker (the only device)", &r);
            let pa = gc.get_primary_training_device().await;
            run.check(
                "the primary device is as before (the capability lists reorder between reads, so only the primary section is compared)",
                pb.ok().zip(pa.ok()).is_some_and(|(b, a)| {
                    b["PrimaryTrainingDevice"] == a["PrimaryTrainingDevice"]
                        && b["WearableDevices"] == a["WearableDevices"]
                }),
            );
        } else {
            println!("SKIP set_primary_training_device and set_primary_activity_tracker: {} devices, a setter could change the primary", list.len());
        }
    }
    let r = gc.send_scheduled_workouts_to_devices().await;
    run.result("send_scheduled_workouts_to_devices", &r);
    // zones: write what is there
    let hr = gc.get_heart_rate_zones().await;
    run.result("get_heart_rate_zones", &hr);
    if let Some(zones) = hr.as_ref().ok().and_then(|z| z.as_array().cloned()) {
        if !zones.is_empty() {
            let r = gc.update_heart_rate_zones(&zones).await;
            run.result("update_heart_rate_zones (same values)", &r);
            let after = gc.get_heart_rate_zones().await;
            run.check(
                "heart rate zones are as before",
                after.is_ok_and(|a| Some(&a) == hr.as_ref().ok()),
            );
        }
    }
    let pw = gc.get_power_zones().await;
    run.result("get_power_zones", &pw);
    if let Some(zones) = pw.as_ref().ok().and_then(|z| z.as_array().cloned()) {
        if zones.is_empty() {
            println!("SKIP update_power_zones: the account has no power zones to rewrite");
        } else {
            let r = gc.update_power_zones(&zones).await;
            run.result("update_power_zones (same values)", &r);
            let after = gc.get_power_zones().await;
            run.check(
                "power zones are as before",
                after.is_ok_and(|a| Some(&a) == pw.as_ref().ok()),
            );
        }
    }
}

async fn nutrition(gc: &GarminConnect, run: &mut Run) {
    use garmin_connect::{FoodLogEdit, QuickAdd};
    let day = Utc::now() - Duration::days(3);
    let before = gc.get_food_logs(Some(day)).await;
    run.result("get_food_logs (before)", &before);
    let meals = gc.get_meals(Some(day)).await;
    run.result("get_meals", &meals);
    let meal_id = meals.as_ref().ok().and_then(|m| {
        matching(m, &|o| o["mealId"].is_number())
            .first()
            .and_then(|o| o["mealId"].as_u64())
    });
    if let Ok(m) = &meals {
        println!("     meals: {}", keys(m));
        let first = m.get("meals").and_then(|l| l.get(0)).or_else(|| m.get(0));
        println!(
            "     first meal keys: {}",
            first.map(keys).unwrap_or_default()
        );
    }
    if meal_id.is_none() {
        println!("     the account lists no meals: trying the first standard meal id");
    }
    let meal_id = meal_id.unwrap_or(1);
    let noon = chrono::NaiveTime::from_hms_opt(12, 0, 0).expect("noon");
    let quick = QuickAdd {
        calories: 1,
        name: Some(MARKER),
        ..Default::default()
    };
    let added = gc.quick_add_food(day, meal_id, noon, &quick).await;
    run.result("quick_add_food", &added);
    if let Err(e) = &added {
        println!(
            "     {}",
            e.to_string().chars().take(200).collect::<String>()
        );
        return;
    }
    println!("     answer: {}", keys(added.as_ref().unwrap()));
    let log = gc.get_food_logs(Some(day)).await.unwrap_or(Value::Null);
    let entry = matching(&log, &|o| {
        o["logId"].is_string() && o.to_string().contains(MARKER)
    })
    .first()
    .map(|o| (*o).clone());
    run.check("the quick add shows in the food log", entry.is_some());
    if let Some(entry) = entry {
        let log_id = entry["logId"].as_str().unwrap_or("").to_owned();
        ledger(
            "food_log",
            &json!({ "day": day.to_rfc3339(), "logId": log_id }),
        );
        let edit = FoodLogEdit {
            servings: Some(2.0),
            ..Default::default()
        };
        let r = gc.update_food_log(day, &log_id, &edit).await;
        run.result("update_food_log", &r);
        let del = gc.delete_food_logs(day, &[log_id.as_str()]).await;
        run.result("delete_food_logs", &del);
    }
    let after = gc.get_food_logs(Some(day)).await;
    run.check(
        "the food log is as before",
        before
            .ok()
            .zip(after.ok())
            .is_some_and(|(b, a)| canon(&b) == canon(&a)),
    );
}

/// Look for anything the checks could have left behind: every object carries the marker.
async fn leftovers(gc: &GarminConnect, run: &mut Run) {
    let far = Utc::now() + Duration::days(400);
    let reads: Vec<(&str, Result<Value, garmin_connect::Error>)> = vec![
        (
            "activities",
            gc.get_activities(Some(0), Some(100), None, None).await,
        ),
        ("courses", gc.get_courses().await),
        ("course favourites", gc.get_course_favorites().await),
        ("gear (v2)", gc.get_gear_list_v2(0, 200).await),
        ("workouts", gc.get_workouts(Some(0), Some(100)).await),
        (
            "calendar, 400 days ahead",
            gc.get_calendar_month(far.year(), far.month()).await,
        ),
        (
            "calendar, this month",
            gc.get_calendar_month(Utc::now().year(), Utc::now().month())
                .await,
        ),
        (
            "food log, 3 days ago",
            gc.get_food_logs(Some(Utc::now() - Duration::days(3))).await,
        ),
        (
            "sleep, 3 days ago",
            gc.get_sleep_data(Some(Utc::now() - Duration::days(3)))
                .await,
        ),
    ];
    for (what, read) in reads {
        match read {
            Ok(v) => run.check(
                &format!("no {MARKER} in {what}"),
                !v.to_string().contains(MARKER),
            ),
            Err(e) => run.check(&format!("could not read {what}: {e}"), false),
        }
    }
    let day = Utc::now();
    let w = gc
        .get_weigh_ins(day - Duration::days(1), Some(day + Duration::days(1)))
        .await;
    run.check(
        "no 61.37 kg weigh-in left",
        w.is_ok_and(|v| matching(&v, &|o| o["weight"].as_f64() == Some(61370.0)).is_empty()),
    );
    let b = gc
        .get_blood_pressure(day - Duration::days(1), Some(day + Duration::days(1)))
        .await;
    run.check(
        "no 119/79 reading left",
        b.is_ok_and(|v| {
            matching(&v, &|o| {
                o["systolic"].as_u64() == Some(119) && o["diastolic"].as_u64() == Some(79)
            })
            .is_empty()
        }),
    );
}

async fn event(gc: &GarminConnect, run: &mut Run) {
    // Garmin refuses an event a year or more ahead
    let day = Utc::now() + Duration::days(300);
    let (year, mon) = (day.year(), day.month());
    let before = gc.get_calendar_month(year, mon).await;
    run.result("calendar month read (before)", &before);
    let mut event = json!({
        "id": null,
        "eventName": MARKER,
        "date": day.format("%Y-%m-%d").to_string(),
        "eventType": "running",
        "location": "zz",
        "eventTimeLocal": {"startTimeHhMm": "07:00", "timeZoneId": ZONE},
        "completionTarget": {"value": 10000.0, "unit": "meter", "unitType": "distance"},
        "shareableEventUuid": null,
        "eventPrivacy": {"label": "PRIVATE", "value": 2},
        "eventCustomization": null,
        "url": null,
        "note": null,
        "primaryEvent": false,
        "race": true,
    });
    let created = gc.create_calendar_event(&event).await;
    run.result("create_calendar_event", &created);
    let Ok(created) = created else { return };
    println!("     answer: {}", keys(&created));
    let Some(id) = created["id"].as_u64() else {
        run.check(
            "the answer holds an id (look for zz-gcrs-test events)",
            false,
        );
        return;
    };
    ledger("calendar_event", &json!({ "id": id }));
    let month = gc
        .get_calendar_month(year, mon)
        .await
        .map(|m| m.to_string())
        .unwrap_or_default();
    run.check(
        "the event shows in the calendar month",
        month.contains(MARKER),
    );
    event["id"] = json!(id);
    event["eventName"] = json!(format!("{MARKER}-2"));
    let r = gc.update_calendar_event(id, &event).await;
    run.result("update_calendar_event", &r);
    let month = gc
        .get_calendar_month(year, mon)
        .await
        .map(|m| m.to_string())
        .unwrap_or_default();
    run.check(
        "the new name shows in the calendar month",
        month.contains(&format!("{MARKER}-2")),
    );
    let r = gc.delete_calendar_event(id).await;
    run.result("delete_calendar_event", &r);
    let after = gc.get_calendar_month(year, mon).await;
    run.check(
        "the event is gone and the month is as before",
        after.is_ok_and(|a| !a.to_string().contains(MARKER) && Some(&a) == before.as_ref().ok()),
    );
}

/// Which day does a delete need? The adds take a time zone; the deletes take only a date.
/// Delete with a day that is certainly wrong, read back, then with the right one.
async fn deleteday(gc: &GarminConnect, run: &mut Run) {
    let from = Utc::now() - Duration::days(1);
    let to = Utc::now() + Duration::days(1);
    let wrong = Utc::now() - Duration::days(2);
    let is_w = |o: &Value| o["samplePk"].is_number() && o["weight"].as_f64() == Some(61370.0);
    let added = gc
        .add_weigh_in(61.37, garmin_connect::WeightUnit::Kilograms, None, ZONE)
        .await;
    run.result("add_weigh_in", &added);
    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    let pk = gc.get_weigh_ins(from, Some(to)).await.ok().and_then(|v| {
        matching(&v, &is_w)
            .first()
            .and_then(|o| o["samplePk"].as_u64())
    });
    run.check("the weigh-in is there", pk.is_some());
    let Some(pk) = pk else { return };
    ledger("weigh_in", &json!({ "id": pk }));
    let r = gc.delete_weigh_in(pk, wrong, ZONE).await;
    println!(
        "     delete with the wrong day: {}",
        if r.is_ok() { "answered ok" } else { "refused" }
    );
    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    let left = gc
        .get_weigh_ins(from, Some(to))
        .await
        .is_ok_and(|v| !matching(&v, &is_w).is_empty());
    println!("     weigh-in still there after the wrong-day delete: {left}");
    let r = gc.delete_weigh_in(pk, Utc::now(), ZONE).await;
    run.result("delete_weigh_in with the right day", &r);
    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    let gone = gc
        .get_weigh_ins(from, Some(to))
        .await
        .is_ok_and(|v| matching(&v, &is_w).is_empty());
    run.check("the weigh-in is gone after the right-day delete", gone);
    if let Ok(settings) = gc.get_user_settings().await {
        let mut zones = Vec::new();
        collect_zone_keys(&settings, &mut zones);
        println!("     profile time zone keys: {}", zones.join(" | "));
    }
}

fn collect_zone_keys(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                if k.to_lowercase().contains("timezone") && !x.is_object() && !x.is_array() {
                    out.push(format!("{k}={x}"));
                }
                collect_zone_keys(x, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| collect_zone_keys(x, out)),
        _ => {}
    }
}

/// The realistic wrong day: an entry made late in the evening UTC is already the next day in
/// `ZONE`. Delete it with the same instant (so the day is read in the process zone, run this
/// with `TZ=UTC`), read back, then with an instant whose process day is the account's day.
async fn deletecross(gc: &GarminConnect, run: &mut Run) {
    let base = Utc::now() - Duration::days(1);
    let x = DateTime::from_timestamp(
        base.date_naive()
            .and_hms_opt(20, 0, 0)
            .map_or(0, |t| t.and_utc().timestamp()),
        0,
    )
    .unwrap_or(base);
    let right = x + Duration::hours(7);
    let from = x - Duration::days(2);
    let to = x + Duration::days(3);
    println!(
        "     entry at {x} (UTC day {}), account-day instant {right}",
        x.date_naive()
    );
    let pause = || tokio::time::sleep(std::time::Duration::from_secs(3));
    // weigh-in
    let is_w = |o: &Value| o["samplePk"].is_number() && o["weight"].as_f64() == Some(61370.0);
    let add = gc
        .add_weigh_in(61.37, garmin_connect::WeightUnit::Kilograms, Some(x), ZONE)
        .await;
    run.result("add_weigh_in at the evening instant", &add);
    pause().await;
    let pk = gc.get_weigh_ins(from, Some(to)).await.ok().and_then(|v| {
        matching(&v, &is_w)
            .first()
            .and_then(|o| o["samplePk"].as_u64())
    });
    run.check("the weigh-in is there", pk.is_some());
    if let Some(pk) = pk {
        ledger("weigh_in", &json!({ "id": pk }));
        let r = gc.delete_weigh_in(pk, x, ZONE).await;
        println!(
            "     delete_weigh_in(same instant): {}",
            if r.is_ok() { "answered ok" } else { "refused" }
        );
        pause().await;
        let left = gc
            .get_weigh_ins(from, Some(to))
            .await
            .is_ok_and(|v| !matching(&v, &is_w).is_empty());
        println!("     RESULT weigh-in still there after the same-instant delete: {left}");
        if left {
            let r = gc.delete_weigh_in(pk, right, ZONE).await;
            run.result("delete_weigh_in with the account's day", &r);
            pause().await;
            let gone = gc
                .get_weigh_ins(from, Some(to))
                .await
                .is_ok_and(|v| matching(&v, &is_w).is_empty());
            run.check("the weigh-in is gone", gone);
        }
    }
    // blood pressure
    let is_b = |o: &Value| {
        o["systolic"].as_u64() == Some(119)
            && o["diastolic"].as_u64() == Some(79)
            && o["version"].is_number()
    };
    let add = gc
        .set_blood_pressure(119, 79, Some(61), Some(x), ZONE, MARKER)
        .await;
    run.result("set_blood_pressure at the evening instant", &add);
    pause().await;
    let version = gc
        .get_blood_pressure(from, Some(to))
        .await
        .ok()
        .and_then(|v| {
            matching(&v, &is_b)
                .first()
                .and_then(|o| o["version"].as_u64())
        });
    run.check("the reading is there", version.is_some());
    if let Some(version) = version {
        ledger("blood_pressure", &json!({ "id": version }));
        let r = gc.delete_blood_pressure(version, x, ZONE).await;
        println!(
            "     delete_blood_pressure(same instant): {}",
            if r.is_ok() { "answered ok" } else { "refused" }
        );
        pause().await;
        let left = gc
            .get_blood_pressure(from, Some(to))
            .await
            .is_ok_and(|v| !matching(&v, &is_b).is_empty());
        println!("     RESULT reading still there after the same-instant delete: {left}");
        if left {
            let r = gc.delete_blood_pressure(version, right, ZONE).await;
            run.result("delete_blood_pressure with the account's day", &r);
            pause().await;
            let gone = gc
                .get_blood_pressure(from, Some(to))
                .await
                .is_ok_and(|v| matching(&v, &is_b).is_empty());
            run.check("the reading is gone", gone);
        }
    }
    // nap
    let (end, start) = (x + Duration::minutes(10), x);
    let base_a = gc.get_naps(Some(x)).await.ok();
    let base_b = gc.get_naps(Some(right)).await.ok();
    let add = gc.add_nap(start, end, ZONE).await;
    run.result("add_nap at the evening instant", &add);
    if add.is_ok() {
        ledger("nap", &json!({ "id": start.timestamp() }));
        pause().await;
        let r = gc.delete_nap(x, start, ZONE).await;
        println!(
            "     delete_nap(same instant): {}",
            if r.is_ok() { "answered ok" } else { "refused" }
        );
        pause().await;
        let same = gc.get_naps(Some(x)).await.ok() == base_a
            && gc.get_naps(Some(right)).await.ok() == base_b;
        println!("     RESULT naps back to baseline after the same-instant delete: {same}");
        if !same {
            let r = gc.delete_nap(right, start, ZONE).await;
            run.result("delete_nap with the account's day", &r);
            pause().await;
            let ok = gc.get_naps(Some(x)).await.ok() == base_a
                && gc.get_naps(Some(right)).await.ok() == base_b;
            run.check("naps are back to baseline", ok);
        }
    }
}

async fn cleanup(gc: &GarminConnect, run: &mut Run) {
    let Ok(text) = std::fs::read_to_string(ledger_path()) else {
        println!("no ledger, nothing to clean");
        return;
    };
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let data = &v["data"];
        let id = data["id"].as_u64().unwrap_or(0);
        match v["kind"].as_str().unwrap_or("") {
            "calendar_note" => {
                let r = gc.delete_calendar_note(id).await;
                // an object that is already gone answers 404: that is fine
                println!(
                    "cleanup calendar_note: {}",
                    if r.is_ok() {
                        "deleted"
                    } else {
                        "already gone or refused"
                    }
                );
            }
            "scheduled_workout" => {
                let r = gc.unschedule_workout(id).await;
                println!(
                    "cleanup scheduled_workout: {}",
                    if r.is_ok() {
                        "removed"
                    } else {
                        "already gone or refused"
                    }
                );
            }
            "workout" => {
                let wid = data["workoutId"].to_string().trim_matches('"').to_owned();
                let r = gc.delete_workout(&wid).await;
                println!(
                    "cleanup workout: {}",
                    if r.is_ok() {
                        "deleted"
                    } else {
                        "already gone or refused"
                    }
                );
            }
            "gear" => {
                let uuid = data["uuid"].as_str().unwrap_or("").to_owned();
                let r = gc.delete_gear(&uuid).await;
                println!(
                    "cleanup gear: {}",
                    if r.is_ok() {
                        "deleted"
                    } else {
                        "already gone or refused"
                    }
                );
            }
            "weigh_in" => {
                let r = gc.delete_weigh_in(id, Utc::now(), ZONE).await;
                println!(
                    "cleanup weigh-in: {}",
                    if r.is_ok() {
                        "deleted"
                    } else {
                        "already gone or refused"
                    }
                );
            }
            "blood_pressure" => {
                let r = gc.delete_blood_pressure(id, Utc::now(), ZONE).await;
                println!(
                    "cleanup blood pressure: {}",
                    if r.is_ok() {
                        "deleted"
                    } else {
                        "already gone or refused"
                    }
                );
            }
            "sleep_note" => {
                if let Some(day) = data["day"]
                    .as_str()
                    .and_then(|d| DateTime::parse_from_rfc3339(d).ok())
                {
                    let r = gc.delete_sleep_note(day.with_timezone(&Utc)).await;
                    println!(
                        "cleanup sleep note: {}",
                        if r.is_ok() {
                            "deleted"
                        } else {
                            "already gone or refused"
                        }
                    );
                }
            }
            "nap" => {
                let start = DateTime::from_timestamp(id as i64, 0).unwrap_or_else(Utc::now);
                let a = gc.delete_nap(Utc::now(), start, ZONE).await.is_ok();
                let b = gc
                    .delete_nap(Utc::now(), start - Duration::minutes(5), ZONE)
                    .await
                    .is_ok();
                println!(
                    "cleanup nap: {}",
                    if a || b {
                        "deleted"
                    } else {
                        "already gone or refused"
                    }
                );
            }
            "activity" => {
                let r = gc.delete_activity(id).await;
                println!(
                    "cleanup activity: {}",
                    if r.is_ok() {
                        "deleted"
                    } else {
                        "already gone or refused"
                    }
                );
            }
            "food_log" => {
                if let (Some(d), Some(l)) = (
                    data["day"]
                        .as_str()
                        .and_then(|d| DateTime::parse_from_rfc3339(d).ok()),
                    data["logId"].as_str(),
                ) {
                    let r = gc.delete_food_logs(d.with_timezone(&Utc), &[l]).await;
                    println!(
                        "cleanup food log: {}",
                        if r.is_ok() {
                            "deleted"
                        } else {
                            "already gone or refused"
                        }
                    );
                }
            }
            "calendar_event" => {
                let r = gc.delete_calendar_event(id).await;
                println!(
                    "cleanup calendar event: {}",
                    if r.is_ok() {
                        "deleted"
                    } else {
                        "already gone or refused"
                    }
                );
            }
            "course" => {
                let r = gc.delete_course(id).await;
                println!(
                    "cleanup course: {}",
                    if r.is_ok() {
                        "deleted"
                    } else {
                        "already gone or refused"
                    }
                );
            }
            other => {
                println!("cleanup: unknown kind {other}");
                run.failed = true;
            }
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("GARMIN_WRITES_OK").as_deref() != Ok("yes-revert-everything") {
        eprintln!(
            "set GARMIN_WRITES_OK=yes-revert-everything: this example writes to a real account"
        );
        std::process::exit(2);
    }
    let tokens =
        PathBuf::from(std::env::var("GARMIN_TOKEN_DIR").unwrap_or_else(|_| "tokens".into()));
    let gc = GarminConnect::new(Credentials::new("", ""), "garmin.com")?;
    if gc.load_token_by_file(&tokens).await.is_err() {
        eprintln!(
            "no saved tokens in {}; this example never logs in",
            tokens.display()
        );
        std::process::exit(2);
    }
    let family = std::env::args().nth(1).unwrap_or_default();
    let mut run = Run { failed: false };
    match family.as_str() {
        "calendar-note" => calendar_note(&gc, &mut run).await,
        "workout" => workout(&gc, &mut run).await,
        "gear" => gear(&gc, &mut run).await,
        "course" => course(&gc, &mut run).await,
        "body" => body(&gc, &mut run).await,
        "event" => event(&gc, &mut run).await,
        "leftovers" => leftovers(&gc, &mut run).await,
        "nutrition" => nutrition(&gc, &mut run).await,
        "misc" => misc(&gc, &mut run).await,
        "deleteday" => deleteday(&gc, &mut run).await,
        "deletecross" => deletecross(&gc, &mut run).await,
        "goal" => goal(&gc, &mut run).await,
        "activity" => activity(&gc, &mut run).await,
        "sleep" => sleep(&gc, &mut run).await,
        "cleanup" => cleanup(&gc, &mut run).await,
        other => {
            eprintln!("unknown family {other:?}");
            std::process::exit(2);
        }
    }
    gc.export_token_to_file(&tokens).await?;
    if run.failed {
        eprintln!("SOME STEP FAILED: run `cleanup` and check the account");
        std::process::exit(1);
    }
    Ok(())
}
