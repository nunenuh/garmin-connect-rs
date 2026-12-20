//! A client built from an access token, the exact targets a Rust backend compares against a
//! recording, and the two additive variants (user settings without the slash, a raw weigh-in).

mod common;

use common::{fake_garmin, Frozen};
use garmin_connect::GarminConnect;
use serde_json::json;
use std::sync::Arc;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn seeded() -> (MockServer, GarminConnect) {
    let server = fake_garmin().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": 1})))
        .mount(&server)
        .await;
    let gc = GarminConnect::session_builder("tok-41", "runner", "4141")
        .base_urls(
            &server.uri(),
            &server.uri(),
            "https://connect.garmin.com/modern",
        )
        .clock(Arc::new(Frozen))
        .time_zone("UTC")
        .rate_limit_retries(0)
        .build()
        .unwrap();
    (server, gc)
}

/// Every request as `METHOD path?query`, with its Authorization header.
async fn seen(server: &MockServer) -> Vec<(String, String)> {
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| {
            let target = match r.url.query() {
                Some(q) => format!("{} {}?{q}", r.method, r.url.path()),
                None => format!("{} {}", r.method, r.url.path()),
            };
            let auth = r
                .headers
                .get("authorization")
                .map(|v| v.to_str().unwrap().to_owned())
                .unwrap_or_default();
            (target, auth)
        })
        .collect()
}

#[tokio::test]
async fn every_target_is_exact_and_nothing_else_is_sent() {
    let (server, gc) = seeded().await;
    let d = gc.day_instant("2025-12-09").unwrap();
    gc.get_activities(Some(0), Some(100), None, None)
        .await
        .unwrap();
    gc.get_activity(7).await.unwrap();
    gc.get_activity_details(7, Some(2000), Some(4000))
        .await
        .unwrap();
    gc.get_activity_exercise_sets(7).await.unwrap();
    gc.get_activity_hr_in_zones(7).await.unwrap();
    gc.get_activity_splits(7).await.unwrap();
    gc.get_activity_typed_splits(7).await.unwrap();
    gc.get_activity_weather(7).await.unwrap();
    gc.get_activity_gear(7).await.unwrap();
    gc.get_gear_list().await.unwrap();
    gc.get_devices().await.unwrap();
    gc.get_hrv_data(Some(d)).await.unwrap();
    gc.get_training_readiness(Some(d)).await.unwrap();
    gc.get_training_status(Some(d)).await.unwrap();
    gc.get_race_predictions().await.unwrap();
    gc.get_endurance_score(d, Some(d)).await.unwrap();
    gc.get_hill_score(d, Some(d)).await.unwrap();
    gc.get_max_metrics(d, Some(d)).await.unwrap();
    gc.get_personal_records().await.unwrap();
    gc.get_user_summary(Some(d)).await.unwrap();
    gc.get_user_settings_no_slash().await.unwrap();
    gc.get_heart_rate_for_user(Some(d)).await.unwrap();
    gc.get_sleep_data_for_user(Some(d), 60).await.unwrap();
    gc.get_stress_data(Some(d)).await.unwrap();
    gc.get_spo2_data(Some(d)).await.unwrap();
    gc.get_respiration_data(Some(d)).await.unwrap();
    gc.put_activity_raw(7, &json!({"activityName": "x"}))
        .await
        .unwrap();
    gc.add_weigh_in_raw(
        &json!({"dateTimestamp": "a", "gmtTimestamp": "b", "unitKey": "kg", "value": 70.5}),
    )
    .await
    .unwrap();

    let got = seen(&server).await;
    let want = [
        "GET /activitylist-service/activities/search/activities?start=0&limit=100",
        "GET /activity-service/activity/7",
        "GET /activity-service/activity/7/details?maxChartSize=2000&maxPolylineSize=4000",
        "GET /activity-service/activity/7/exerciseSets",
        "GET /activity-service/activity/7/hrTimeInZones",
        "GET /activity-service/activity/7/splits",
        "GET /activity-service/activity/7/typedsplits",
        "GET /activity-service/activity/7/weather",
        "GET /gear-service/gear/filterGear?activityId=7",
        "GET /gear-service/gear/filterGear?userProfilePk=4141",
        "GET /device-service/deviceregistration/devices",
        "GET /hrv-service/hrv/2025-12-09",
        "GET /metrics-service/metrics/trainingreadiness/2025-12-09",
        "GET /metrics-service/metrics/trainingstatus/aggregated/2025-12-09",
        "GET /metrics-service/metrics/racepredictions/latest/runner",
        "GET /metrics-service/metrics/endurancescore?startDate=2025-12-09&endDate=2025-12-09",
        "GET /metrics-service/metrics/hillscore?startDate=2025-12-09&endDate=2025-12-09",
        "GET /metrics-service/metrics/maxmet/daily/2025-12-09/2025-12-09",
        "GET /personalrecord-service/personalrecord/prs/runner",
        "GET /usersummary-service/usersummary/daily/runner?calendarDate=2025-12-09",
        "GET /userprofile-service/userprofile/user-settings",
        "GET /wellness-service/wellness/dailyHeartRate/runner?date=2025-12-09",
        "GET /wellness-service/wellness/dailySleepData/runner?date=2025-12-09&nonSleepBufferMinutes=60",
        "GET /wellness-service/wellness/dailyStress/2025-12-09",
        "GET /wellness-service/wellness/daily/spo2/2025-12-09",
        "GET /wellness-service/wellness/daily/respiration/2025-12-09",
        "PUT /activity-service/activity/7",
        "POST /weight-service/user-weight",
    ];
    let targets: Vec<&str> = got.iter().map(|(t, _)| t.as_str()).collect();
    assert_eq!(targets, want);
    assert!(got.iter().all(|(_, a)| a == "Bearer tok-41"));
}

#[tokio::test]
async fn the_weigh_in_body_is_sent_as_given() {
    let (server, gc) = seeded().await;
    let body = json!({"dateTimestamp": "a", "gmtTimestamp": "b", "unitKey": "kg", "value": 70.5});
    gc.add_weigh_in_raw(&body).await.unwrap();
    let w = common::last_write(&server).await;
    assert_eq!(w.body, body.to_string());
}

#[tokio::test]
async fn a_401_without_an_oauth1_token_is_the_error_and_sends_nothing_more() {
    let server = fake_garmin().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({"error": "expired"})))
        .mount(&server)
        .await;
    let gc = GarminConnect::session_builder("tok-41", "runner", "4141")
        .base_urls(
            &server.uri(),
            &server.uri(),
            "https://connect.garmin.com/modern",
        )
        .rate_limit_retries(0)
        .build()
        .unwrap();
    let err = gc.get_devices().await.unwrap_err().to_string();
    assert!(err.contains("401"), "{err}");
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn from_access_token_builds_with_defaults() {
    assert!(GarminConnect::from_access_token("t", "n", "1").is_ok());
}
