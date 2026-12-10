//! Read-only probe of Garmin endpoints against a real account: for each candidate GET path it
//! prints the HTTP status and the shape of the answer (top-level key names, or the list length
//! and the first item's key names). It never prints a value (these are health data), and it
//! never writes anything.
//!
//! ```sh
//! GARMIN_EMAIL=me@example.com GARMIN_PASSWORD='…' GARMIN_TOKEN_DIR=./tokens \
//!     cargo run --example probe            # every group
//! cargo run --example probe -- health      # only paths whose group name contains "health"
//! ```
//!
//! Paths use `{date}`, `{start}`, `{end}`, `{displayName}`, `{profileId}` and `{activityId}`
//! (the latest activity); a path whose placeholder cannot be filled is skipped. Several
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
        "/activitylist-service/activities/search/activities?start=0&limit=3",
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
];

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
            .replace("{activityId}", &activity_id);
        let missing = (template.contains("{displayName}") && display_name.is_empty())
            || (template.contains("{profileId}") && profile_id.is_empty())
            || (template.contains("{activityId}") && activity_id.is_empty());
        if missing {
            println!("{group:9} SKIP  {template}");
            continue;
        }
        match gc.get(&format!("{base}{path}")).await {
            Ok(v) => println!("{group:9} 200   {template}  ->  {}", shape(&v)),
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
