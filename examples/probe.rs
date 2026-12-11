//! Read-only probe of Garmin endpoints against a real account: for each candidate GET path it
//! prints the HTTP status and the shape of the answer (top-level key names, or the list length
//! and the first item's key names). It never prints a value (these are health data), and it
//! never writes anything.
//!
//! ```sh
//! GARMIN_EMAIL=me@example.com GARMIN_PASSWORD='…' GARMIN_TOKEN_DIR=./tokens \
//!     cargo run --example probe            # every group
//! cargo run --example probe -- health      # only paths whose group name contains "health"
//! PROBE_SHAPES_DIR=tools/shapes cargo run --example probe   # also write each answer's shape
//! ```
//!
//! A shape file holds key names and JSON kinds only (`number`, `string`, `bool`, `null`, nested
//! objects, lists, and `map` for objects keyed by ids), merged over every item of a list. It
//! never holds a value, so it is safe to commit; `tools/gen_shapes.mjs` turns shapes into the
//! typed structs.
//!
//! Paths use `{date}`, `{start}`, `{end}`, `{displayName}`, `{profileId}` and `{activityId}`
//! (the latest activity; `{gpsActivityId}` and `{strengthActivityId}` are the newest with GPS and
//! the newest strength activity); a path whose placeholder cannot be filled is skipped. Several
//! candidates per feature are listed on purpose: python-garminconnect's paths are leads, and
//! this prints which ones Garmin answers.

use garmin_connect::{Credentials, GarminConnect};
use serde_json::Value;
use std::path::PathBuf;

/// (group, path template). Add candidates here; run the probe; keep the ones that answer.
const CANDIDATES: &[(&str, &str)] = &[
    // health
    ("health", "/hrv-service/hrv/{date}"),
    ("health", "/wellness-service/wellness/dailyStress/{date}"),
    (
        "health",
        "/wellness-service/wellness/bodyBattery/reports/daily?startDate={date}&endDate={date}",
    ),
    (
        "health",
        "/wellness-service/wellness/bodyBattery/events/{date}",
    ),
    (
        "health",
        "/wellness-service/wellness/daily/respiration/{date}",
    ),
    ("health", "/wellness-service/wellness/daily/spo2/{date}"),
    (
        "health",
        "/healthstatus-service/healthstatus/summary/{date}",
    ),
    // training
    (
        "training",
        "/metrics-service/metrics/trainingreadiness/{date}",
    ),
    (
        "training",
        "/metrics-service/metrics/trainingstatus/aggregated/{date}",
    ),
    (
        "training",
        "/metrics-service/metrics/trainingstatus/daily/{date}",
    ),
    (
        "training",
        "/metrics-service/metrics/trainingloadbalance/latest/{date}",
    ),
    (
        "training",
        "/metrics-service/metrics/maxmet/daily/{date}/{date}",
    ),
    ("training", "/metrics-service/metrics/maxmet/latest/{date}"),
    (
        "training",
        "/metrics-service/metrics/racepredictions/latest/{displayName}",
    ),
    (
        "training",
        "/metrics-service/metrics/endurancescore?startDate={start}&endDate={date}",
    ),
    (
        "training",
        "/metrics-service/metrics/hillscore?startDate={start}&endDate={date}",
    ),
    ("training", "/fitnessage-service/fitnessage/v2/{date}"),
    // zones
    ("zones", "/biometric-service/heartRateZones"),
    ("zones", "/biometric-service/powerZones/sports/all"),
    (
        "zones",
        "/biometric-service/biometric/latestFunctionalThresholdPower/CYCLING",
    ),
    (
        "zones",
        "/biometric-service/biometric/latestLactateThreshold",
    ),
    (
        "zones",
        "/biometric-service/criticalSwimSpeed/latest/{date}",
    ),
    // activity detail
    (
        "activity",
        "/activitylist-service/activities/search/activities?start=0&limit=100",
    ),
    (
        "activity",
        "/activity-service/activity/{activityId}/details?maxChartSize=200&maxPolylineSize=200",
    ),
    ("activity", "/activity-service/activity/{activityId}/splits"),
    (
        "activity",
        "/activity-service/activity/{activityId}/typedsplits",
    ),
    (
        "activity",
        "/activity-service/activity/{activityId}/split_summaries",
    ),
    (
        "activity",
        "/activity-service/activity/{activityId}/weather",
    ),
    (
        "activity",
        "/activity-service/activity/{activityId}/hrTimeInZones",
    ),
    (
        "activity",
        "/activity-service/activity/{activityId}/powerTimeInZones",
    ),
    (
        "activity",
        "/activity-service/activity/{activityId}/exerciseSets",
    ),
    (
        "activity",
        "/gear-service/gear/filterGear?activityId={activityId}",
    ),
    ("activity", "/activity-service/activity/activityTypes"),
    // activity, more leads (v0.6.0)
    ("activityx", "/activity-service/activity/{activityId}/laps"),
    ("activityx", "/activity-service/activity/{activityId}/adjacent"),
    ("activityx", "/activity-service/activity/{activityId}/adjacentActivities"),
    ("activityx", "/activitylist-service/activities/{activityId}/adjacent"),
    ("activityx", "/activity-service/activity/{activityId}/polyline"),
    ("activityx", "/activity-service/activity/{activityId}/polyline/full"),
    ("activityx", "/activity-service/activity/{activityId}/polyline/200"),
    ("activityx", "/activity-service/activity/{activityId}/map"),
    ("activityx", "/activity-service/activity/{activityId}/mapDetails"),
    ("activityx", "/activity-service/activity/{activityId}/segments"),
    ("activityx", "/activity-service/activity/{activityId}/personalRecords"),
    ("activityx", "/personalrecord-service/personalrecord/activity/{activityId}"),
    ("activityx", "/personalrecord-service/personalrecord/prs/{displayName}"),
    ("activityx", "/activity-service/activity/eventTypes"),
    ("activityx", "/activity-service/activity/{activityId}"),
    ("activityx", "/activitylist-service/activities/search/activities?start=0&limit=2&activityType=running"),
    ("activityx", "/activitylist-service/activities/search/activities?start=0&limit=2&startDate={start}&endDate={date}"),
    ("activityy", "/activity-service/activity/{activityId}/relatedActivities"),
    ("activityy", "/activity-service/activity/{activityId}/prev"),
    ("activityy", "/activity-service/activity/{activityId}/previous"),
    ("activityy", "/activity-service/activity/{activityId}/next"),
    ("activityy", "/activitylist-service/activities/{activityId}/previous"),
    ("activityy", "/activity-service/activity/adjacent/{activityId}"),
    ("activityy", "/activity-service/activity/{activityId}/nextPrev"),
    ("activityy", "/segment-service/segment/activity/{activityId}"),
    ("activityy", "/activity-service/activity/{activityId}/segmentEfforts"),
    ("activityy", "/activity-service/activity/{activityId}/workoutSteps"),
    ("activityy", "/activity-service/activity/{activityId}/relatedAnalysis"),
    ("activityy", "/personalrecord-service/personalrecord/prs/{displayName}?activityId={activityId}"),
    ("activityy", "/activity-service/activity/{activityId}/records"),
    // shapes of activities that have GPS or sets (v0.6.0)
    ("activityd", "/activity-service/activity/{gpsActivityId}/details?maxChartSize=20&maxPolylineSize=20"),
    ("activityd", "/activity-service/activity/{gpsActivityId}/weather"),
    ("activityd", "/activity-service/activity/{gpsActivityId}/laps"),
    ("activityd", "/activity-service/activity/{gpsActivityId}/typedsplits"),
    ("activityd", "/activity-service/activity/{gpsActivityId}/split_summaries"),
    ("activityd", "/activity-service/activity/{strengthActivityId}/exerciseSets"),
    ("activityd", "/activity-service/activity/{strengthActivityId}/hrTimeInZones"),
    // wellness, more leads (v0.7.0)
    ("wellness2", "/wellness-service/wellness/floorsChartData/daily/{date}"),
    ("wellness2", "/wellness-service/wellness/dailySummaryChart/{displayName}?date={date}"),
    ("wellness2", "/wellness-service/wellness/dailyMovement/{date}"),
    ("wellness2", "/wellness-service/wellness/daily/im/{date}"),
    ("wellness2", "/usersummary-service/stats/im/daily/{start}/{date}"),
    ("wellness2", "/usersummary-service/stats/calories/daily/{start}/{date}"),
    ("wellness2", "/usersummary-service/stats/floors/daily/{start}/{date}"),
    ("wellness2", "/usersummary-service/stats/bodybattery/daily/{start}/{date}"),
    ("wellness2", "/usersummary-service/stats/respiration/daily/{start}/{date}"),
    ("wellness2", "/usersummary-service/stats/heartrate/daily/{start}/{date}"),
    ("wellness2", "/usersummary-service/stats/steps/weekly/{date}/4"),
    ("wellness2", "/usersummary-service/stats/stress/weekly/{date}/4"),
    ("wellness2", "/usersummary-service/stats/im/weekly/{start}/{date}"),
    ("wellness2", "/usersummary-service/stats/floors/weekly/{start}/{date}"),
    ("wellness2", "/usersummary-service/stats/hydration/weekly/{start}/{date}"),
    ("wellness2", "/usersummary-service/stats/calories/weekly/{start}/{date}"),
    ("wellness2", "/usersummary-service/stats/heartrate/weekly/{start}/{date}"),
    ("wellness2", "/usersummary-service/stats/steps/monthly/{start}/{date}"),
    ("wellness2", "/sleep-service/stats/sleep/daily/{start}/{date}"),
    ("wellness2", "/sleep-service/stats/sleep/score/daily/{start}/{date}"),
    ("wellness2", "/wellness-service/wellness/dailyNaps/{date}"),
    ("wellness2", "/sleep-service/sleep/naps/{date}"),
    ("wellness2", "/weight-service/weight/range/{start}/{date}?includeAll=true"),
    ("wellness2", "/weight-service/weight/dayview/{date}"),
    ("wellness2", "/bloodpressure-service/bloodpressure/range/{start}/{date}?includeAll=true"),
    ("wellness2", "/usersummary-service/usersummary/lifetimeTotals"),
    ("wellness2", "/usersummary-service/usersummary/lifetime/{displayName}"),
    ("wellness2", "/userstats-service/statistics/{displayName}"),
    ("wellness2", "/usersummary-service/stats/lifetime/{displayName}"),
    ("wellness2", "/userstats-service/wellness/daily/{displayName}?fromDate={start}&untilDate={date}&metricId=60"),
    ("wellness2", "/usersummary-service/usersummary/hydration/daily/{date}"),
    ("wellness3", "/usersummary-service/stats/floors/weekly/{date}/4"),
    ("wellness3", "/usersummary-service/stats/hydration/weekly/{date}/4"),
    ("wellness3", "/usersummary-service/stats/calories/weekly/{date}/4"),
    ("wellness3", "/usersummary-service/stats/heartrate/weekly/{date}/4"),
    ("wellness3", "/usersummary-service/stats/steps/monthly/{date}/3"),
    ("wellness3", "/usersummary-service/stats/steps/monthly/{start}/{date}"),
    ("wellness3", "/usersummary-service/stats/stress/monthly/{date}/3"),
    ("wellness3", "/usersummary-service/usersummary/connectLifetimeTotals/{displayName}"),
    ("wellness3", "/usersummary-service/usersummary/lifetimeStats/{displayName}"),
    ("wellness3", "/usersummary-service/stats/heartrate/{displayName}?startDate={start}&endDate={date}"),
    ("wellness3", "/usersummary-service/stats/rhr/daily/{start}/{date}"),
    ("wellness3", "/sleep-service/stats/sleep/score/{start}/{date}"),
    ("wellness3", "/sleep-service/stats/sleep/{start}/{date}"),
    ("wellness3", "/wellness-service/wellness/dailyHeartRate/{displayName}?date={date}"),
    ("wellness3", "/usersummary-service/usersummary/daily/{displayName}?calendarDate={date}&includeAll=true"),
    ("wellness3", "/userstats-service/wellness/averages/{displayName}?fromDate={start}&untilDate={date}"),
    ("wellness3", "/usersummary-service/stats/averages/{displayName}?fromDate={start}&untilDate={date}"),
    ("wellness3", "/userstats-service/statistics/{displayName}?fromDate={start}&untilDate={date}"),
    // the lifetime totals and averages (v0.7.0)
    ("stats", "/fitnessstats-service/activity?aggregation=lifetime&startDate=1970-01-01&endDate={date}&metric=distance&metric=duration&groupByActivityType=true"),
    // wellness
    (
        "wellness",
        "/usersummary-service/usersummary/daily/{displayName}?calendarDate={date}",
    ),
    (
        "wellness",
        "/usersummary-service/stats/steps/daily/{start}/{date}",
    ),
    (
        "wellness",
        "/usersummary-service/stats/stress/daily/{start}/{date}",
    ),
    (
        "wellness",
        "/usersummary-service/stats/hydration/daily/{start}/{date}",
    ),
    (
        "wellness",
        "/weight-service/weight/dateRange?startDate={start}&endDate={date}",
    ),
    ("wellness", "/weight-service/weight/latest?date={date}"),
    (
        "wellness",
        "/userstats-service/wellness/daily/{displayName}?fromDate={start}&untilDate={date}",
    ),
    (
        "wellness",
        "/usersummary-service/usersummary/connectLifetimeTotals",
    ),
    // account objects
    (
        "account",
        "/gear-service/gear/filterGear?userProfilePk={profileId}",
    ),
    ("account", "/device-service/deviceregistration/devices"),
    (
        "account",
        "/personalrecord-service/personalrecord/prs/{displayName}",
    ),
    ("account", "/badge-service/badge/earned"),
    ("account", "/goal-service/goal/goals"),
    ("account", "/calendar-service/year/2026"),
    // v0.9.0 leads (python-garminconnect, garth): gear
    ("gear", "/gear-service/gear/filterGear?userProfilePk={profileId}"),
    ("gear", "/gear-service/gear/stats/{gearUuid}"),
    ("gear", "/gear-service/gear/user/{profileId}/activityTypes"),
    ("gear", "/gear-service/gear/activities/{gearUuid}/gear?start=0&limit=5"),
    ("gear", "/gear-service/gear/activities/{gearUuid}?start=0&limit=5"),
    ("gear", "/activitylist-service/activities/{gearUuid}/gear?start=0&limit=5"),
    ("gear", "/gear-service/gear/user/{profileId}/gear/default"),
    ("gear", "/gear-service/gear/{gearUuid}"),
    ("gear", "/gear-service/gear/v2/list?start=0&limit=20"),
    ("goalw", "/wellness-service/wellness/wellness-goals/consolidated/steps/{date}"),
    ("goalw", "/biometric-service/heartRateZones/v2?generateDefaults=false"),
    ("goalw", "/biometric-service/heartRateZones/"),
    ("coursew", "/course-service/course/convert/activity/{gpsActivityId}"),
    ("coursew", "/course-service/course/favorites"),
    ("nutw", "/nutrition-service/customFood?start=0&limit=5&includeContent=true"),
    ("nutw", "/nutrition-service/customMeal?start=0&limit=5&includeContent=true"),
    ("nutw", "/nutrition-service/food/search?searchExpression=egg&start=0&limit=3&regionCode=US&languageCode=en"),
    ("goalw", "/biometric-service/powerZones/all"),
    ("sleepw", "/sleep-service/sleep/dailySleep?date={date}"),
    ("sleepw", "/sleep-service/sleep/dailySleepData?date={date}"),
    ("sleepw", "/sleep-service/sleep/naps/{date}?includeOverlaps=true"),
    ("gear", "/gear-service/gear/v2/{gearV2Uuid}"),
    ("gear", "/gear-service/gear/v2/user-gear-types"),
    ("gear", "/gear-service/gear/types"),
    // devices
    ("devices", "/device-service/deviceregistration/devices"),
    ("devices", "/device-service/deviceservice/device-info/settings/{deviceId}"),
    ("devices", "/device-service/deviceservice/mylastused"),
    ("devices", "/web-gateway/device-info/primary-training-device"),
    ("devices", "/device-service/devicelist/solar/{deviceId}?singleDayView=true&startDate={date}&endDate={date}"),
    ("devices", "/device-service/sensors/{deviceId}"),
    ("devices", "/device-service/deviceservice/user-device/{deviceId}"),
    ("devices", "/web-gateway/solar/{deviceId}/{start}/{date}"),
    ("devices", "/device-service/sensors/devices/{deviceId}"),
    ("devices", "/device-service/deviceregistration/devices/{deviceId}"),
    ("devices", "/device-service/devicelist/sensors"),
    // personal records and badges
    ("records", "/personalrecord-service/personalrecord/prs/{displayName}"),
    ("records", "/personalrecord-service/personalrecord/prs/{displayName}?type=1"),
    ("badges", "/badge-service/badge/earned"),
    ("badges", "/badge-service/badge/available?showExclusiveBadge=true"),
    ("badges", "/badgechallenge-service/badgeChallenge/available?start=1&limit=30"),
    ("badges", "/badgechallenge-service/badgeChallenge/non-completed?start=1&limit=30"),
    ("badges", "/badgechallenge-service/badgeChallenge/completed?start=1&limit=30"),
    ("badges", "/adhocchallenge-service/adHocChallenge/historical"),
    ("badges", "/adhocchallenge-service/adHocChallenge/available"),
    ("badges", "/badgechallenge-service/virtualChallenge/inProgress?start=1&limit=30"),
    ("badges", "/badgechallenge-service/virtualChallenge/available?start=1&limit=30"),
    // goals
    ("goals", "/goal-service/goal/goals?status=active"),
    ("goals", "/goal-service/goal/goals?status=future"),
    ("goals", "/goal-service/goal/goals?status=past"),
    ("goals", "/goal-service/goal/effective"),
    ("goals", "/goal-service/goal/goals/effective"),
    ("goals", "/goal-service/goal/effectivegoals"),
    ("goals", "/goal-service/goal/goals?status=active&userProfilePk={profileId}"),
    ("goals", "/usersummary-service/stats/steps/daily/{start}/{date}"),
    ("goals", "/userprofile-service/userprofile/personal-information"),
    ("goals", "/wellness-service/wellness/dailyStepGoal"),
    ("goals", "/goal-service/goal/goals?status=active&start=1&limit=30&sortOrder=asc"),
    // calendar, schedule, plans, courses
    ("calendar", "/calendar-service/year/2026"),
    ("calendar", "/calendar-service/year/2026/month/10"),
    ("calendar", "/calendar-service/year/2026/month/11/day/5/start/1"),
    ("calendar", "/workout-service/schedule/{start}"),
    ("calendar", "/trainingplan-service/trainingplan/plans"),
    ("calendar", "/trainingplan-service/trainingplan/plans?limit=10"),
    ("calendar", "/trainingplan-service/trainingplan/phased/1"),
    ("calendar", "/course-service/course"),
    ("calendar", "/course-service/course/owner/{displayName}"),
    ("calendar", "/web-gateway/course/owner/"),
    ("calendar", "/web-gateway/course/favorites"),
    // menstrual, pregnancy
    ("menstrual", "/periodichealth-service/menstrualcycle/dayview/{date}"),
    ("menstrual", "/periodichealth-service/menstrualcycle/calendar/{start}/{date}"),
    ("menstrual", "/periodichealth-service/menstrualcycle/pregnancysnapshot"),
    // nutrition
    ("nutrition", "/nutrition-service/food/logs/{date}"),
    ("nutrition", "/nutrition-service/settings/{date}"),
    ("nutrition", "/nutrition-service/meals/{date}"),
    ("nutrition", "/nutrition-service/food/search?query=egg&start=0&limit=5"),
    ("nutrition", "/nutrition-service/food/recent"),
    ("nutrition", "/nutrition-service/food/recents"),
    ("nutrition", "/nutrition-service/food/logs/{start}/{date}"),
    ("nutrition", "/nutrition-service/meals/{start}/{date}"),
    ("nutrition", "/nutrition-service/summary/{start}/{date}"),
    ("nutrition", "/nutrition-service/food/summary/{start}/{date}"),
    ("nutrition", "/nutrition-service/food/weekly/{date}"),
    ("nutrition", "/nutrition-service/meals/weekly/{date}"),
    ("nutrition", "/nutrition-service/food/favorites"),
    ("menstrual", "/periodichealth-service/menstrualcycle/cyclesummary/{start}/{date}"),
    ("menstrual", "/periodichealth-service/menstrualcycle/summary/{date}"),
    ("menstrual", "/periodichealth-service/menstrualcycle/dayview/{start}"),
];

/// The shape of a value: kinds and key names, never values.
fn infer(v: &Value) -> Value {
    use serde_json::json;
    match v {
        Value::Null => json!("null"),
        Value::Bool(_) => json!("bool"),
        Value::Number(_) => json!("number"),
        Value::String(_) => json!("string"),
        Value::Array(a) => match a.iter().map(infer).reduce(|x, y| merge(&x, &y)) {
            Some(item) => json!({"list": item}),
            None => json!("emptylist"),
        },
        Value::Object(m) => {
            let id_keys = m.len() > 1
                && m.keys()
                    .all(|k| k.len() >= 4 && k.chars().all(|c| c.is_ascii_digit()));
            if id_keys {
                let item = m.values().map(infer).reduce(|x, y| merge(&x, &y));
                return json!({"map": item.unwrap_or(json!("mixed"))});
            }
            let fields: serde_json::Map<String, Value> =
                m.iter().map(|(k, v)| (k.clone(), infer(v))).collect();
            json!({"object": fields})
        }
    }
}

/// Merge two shapes of the same position (items of a list): `null` gives way to anything,
/// two different kinds become `mixed`, objects take the union of their keys.
#[allow(
    clippy::many_single_char_names,
    reason = "two documents, a and b, and their members"
)]
fn merge(a: &Value, b: &Value) -> Value {
    use serde_json::json;
    match (a, b) {
        _ if a == b => a.clone(),
        (Value::String(x), other) | (other, Value::String(x)) if x == "null" => other.clone(),
        (Value::String(x), other) | (other, Value::String(x))
            if x == "emptylist" && other.get("list").is_some() =>
        {
            other.clone()
        }
        (Value::Object(x), Value::Object(y)) => {
            if let (Some(p), Some(q)) = (x.get("object"), y.get("object")) {
                let (p, q) = (p.as_object().unwrap(), q.as_object().unwrap());
                let mut out = p.clone();
                for (k, v) in q {
                    let merged = out.get(k).map_or_else(|| v.clone(), |old| merge(old, v));
                    out.insert(k.clone(), merged);
                }
                json!({"object": out})
            } else if let (Some(p), Some(q)) = (x.get("list"), y.get("list")) {
                json!({"list": merge(p, q)})
            } else if let (Some(p), Some(q)) = (x.get("map"), y.get("map")) {
                json!({"map": merge(p, q)})
            } else {
                json!("mixed")
            }
        }
        _ => json!("mixed"),
    }
}

fn slug(template: &str) -> String {
    let path = template.split('?').next().unwrap_or(template);
    path.trim_matches('/')
        .replace("{date}", "date")
        .replace("{displayName}", "name")
        .replace("{activityId}", "activity")
        .replace("{gpsActivityId}", "gps")
        .replace("{strengthActivityId}", "strength")
        .replace("{gearUuid}", "gear")
        .replace("{gearV2Uuid}", "gearv2")
        .replace("{deviceId}", "device")
        .replace("{start}", "start")
        .replace(|c: char| !c.is_ascii_alphanumeric(), "_")
}

fn shape(v: &Value) -> String {
    let keys = |m: &serde_json::Map<String, Value>| {
        let mut k: Vec<&str> = m.keys().map(String::as_str).collect();
        k.sort_unstable();
        k.truncate(14);
        k.join(",")
    };
    match v {
        Value::Object(m) => format!("object [{}]", keys(m)),
        Value::Array(a) => match a.first() {
            Some(Value::Object(m)) => format!("list of {} [{}]", a.len(), keys(m)),
            Some(_) => format!("list of {} scalars", a.len()),
            None => "empty list".into(),
        },
        Value::Null => "null".into(),
        _ => "scalar".into(),
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let env = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let filter = std::env::args().nth(1);
    let tokens = PathBuf::from(env("GARMIN_TOKEN_DIR").unwrap_or_else(|| "tokens".into()));

    let mut gc = GarminConnect::new(Credentials::new("", ""), "garmin.com")?;
    if gc.load_token_by_file(&tokens).await.is_err() {
        let (Some(email), Some(password)) = (env("GARMIN_EMAIL"), env("GARMIN_PASSWORD")) else {
            eprintln!(
                "no tokens in {}; set GARMIN_EMAIL and GARMIN_PASSWORD",
                tokens.display()
            );
            std::process::exit(2);
        };
        gc.login_with(&email, &password).await?;
    }

    let profile = gc.get_user_profile().await?;
    let display_name = profile["displayName"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let profile_id = profile["profileId"]
        .as_u64()
        .map(|n| n.to_string())
        .unwrap_or_default();
    let today = chrono::Utc::now().date_naive();
    let date = today.format("%Y-%m-%d").to_string();
    let start = (today - chrono::Days::new(6))
        .format("%Y-%m-%d")
        .to_string();
    let latest = gc.get_activities(Some(0), Some(1), None, None).await?;
    let activity_id = latest[0]["activityId"]
        .as_u64()
        .map(|n| n.to_string())
        .unwrap_or_default();

    // the newest activity with GPS, and the newest strength activity, for shapes the latest
    // activity may not have
    let recent = gc.get_activities(Some(0), Some(100), None, None).await?;
    let pick = |keep: &dyn Fn(&Value) -> bool| {
        recent
            .as_array()
            .and_then(|l| l.iter().find(|a| keep(a)))
            .and_then(|a| a["activityId"].as_u64())
            .map(|n| n.to_string())
            .unwrap_or_default()
    };
    let gps_id = pick(&|a| !a["startLatitude"].is_null());
    let strength_id = pick(&|a| a["activityType"]["typeKey"] == "strength_training");

    // ids for the account-object paths: the first gear and the first device, when there is one
    let first = |v: Result<Value, garmin_connect::Error>, keys: &[&str]| {
        v.ok()
            .and_then(|l| l.as_array().and_then(|a| a.first().cloned()))
            .and_then(|o| keys.iter().find_map(|k| o.get(*k).cloned()))
            .map(|x| x.as_str().map_or_else(|| x.to_string(), str::to_owned))
            .unwrap_or_default()
    };
    let gear_uuid = first(
        gc.get(&format!(
            "https://connectapi.garmin.com/gear-service/gear/filterGear?userProfilePk={profile_id}"
        ))
        .await,
        &["uuid", "gearUUID"],
    );
    let gear_v2_uuid = first(
        gc.get("https://connectapi.garmin.com/gear-service/gear/v2/list?start=0&limit=20")
            .await,
        &["uuid"],
    );
    let device_id = first(
        gc.get("https://connectapi.garmin.com/device-service/deviceregistration/devices")
            .await,
        &["deviceId"],
    );

    let mut written = std::collections::HashSet::new();
    let base = "https://connectapi.garmin.com";
    for (group, template) in CANDIDATES {
        if filter.as_deref().is_some_and(|f| !group.contains(f)) {
            continue;
        }
        let path = template
            .replace("{date}", &date)
            .replace("{start}", &start)
            .replace("{end}", &date)
            .replace("{displayName}", &display_name)
            .replace("{profileId}", &profile_id)
            .replace("{gpsActivityId}", &gps_id)
            .replace("{strengthActivityId}", &strength_id)
            .replace("{gearUuid}", &gear_uuid)
            .replace("{gearV2Uuid}", &gear_v2_uuid)
            .replace("{deviceId}", &device_id)
            .replace("{activityId}", &activity_id);
        let missing = (template.contains("{displayName}") && display_name.is_empty())
            || (template.contains("{profileId}") && profile_id.is_empty())
            || (template.contains("{activityId}") && activity_id.is_empty())
            || (template.contains("{gpsActivityId}") && gps_id.is_empty())
            || (template.contains("{strengthActivityId}") && strength_id.is_empty())
            || (template.contains("{gearUuid}") && gear_uuid.is_empty())
            || (template.contains("{gearV2Uuid}") && gear_v2_uuid.is_empty())
            || (template.contains("{deviceId}") && device_id.is_empty());
        if missing {
            println!("{group:9} SKIP  {template}");
            continue;
        }
        match gc.get(&format!("{base}{path}")).await {
            Ok(v) => {
                println!("{group:9} 200   {template}  ->  {}", shape(&v));
                if let Some(dir) = env("PROBE_SHAPES_DIR") {
                    // paths that differ only in their query share a file: the first one wins,
                    // so a later narrower call (`limit=2`) never replaces a wider one
                    if written.insert(slug(template)) {
                        std::fs::create_dir_all(&dir)?;
                        let file = format!("{dir}/{}.json", slug(template));
                        std::fs::write(file, serde_json::to_string_pretty(&infer(&v))? + "\n")?;
                    }
                }
            }
            Err(e) => {
                let text = e.to_string();
                let status = text.split(['(', ')']).nth(1).unwrap_or("err");
                println!("{group:9} {status:5} {template}");
            }
        }
    }
    gc.export_token_to_file(&tokens).await?;
    Ok(())
}
