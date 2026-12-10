//! Time in zones, weather and gear of one activity (extensions).

mod common;

use common::{served, served_empty, served_status};
use serde_json::json;

#[tokio::test]
async fn each_read_sends_its_confirmed_request() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_activity_hr_in_zones(55),
        "/activity-service/activity/55/hrTimeInZones",
        None
    );
    check!(
        server,
        gc.get_activity_power_in_zones(55),
        "/activity-service/activity/55/powerTimeInZones",
        None
    );
    check!(
        server,
        gc.get_activity_weather(55),
        "/activity-service/activity/55/weather",
        None
    );
    check!(
        server,
        gc.get_activity_gear(55),
        "/gear-service/gear/filterGear",
        Some("activityId=55")
    );
}

#[tokio::test]
async fn an_activity_id_of_zero_is_rejected_before_any_request() {
    let (server, gc) = served(json!({})).await;
    for (name, got) in [
        ("getActivityHrInZones", gc.get_activity_hr_in_zones(0).await),
        (
            "getActivityPowerInZones",
            gc.get_activity_power_in_zones(0).await,
        ),
        ("getActivityWeather", gc.get_activity_weather(0).await),
        ("getActivityGear", gc.get_activity_gear(0).await),
    ] {
        assert_eq!(
            got.unwrap_err().to_string(),
            format!("Error in {name}: Missing activityId")
        );
    }
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn errors_name_the_method() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    let cases = [
        ("getActivityHrInZones", gc.get_activity_hr_in_zones(5).await),
        (
            "getActivityPowerInZones",
            gc.get_activity_power_in_zones(5).await,
        ),
        ("getActivityWeather", gc.get_activity_weather(5).await),
        ("getActivityGear", gc.get_activity_gear(5).await),
    ];
    for (name, got) in cases {
        assert_eq!(
            got.unwrap_err().to_string(),
            format!("Error in {name}: ERROR: (500), Internal Server Error, {{\"error\":\"boom\"}}")
        );
    }
}

#[tokio::test]
async fn an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_empty().await;
    assert_eq!(gc.get_activity_weather(5).await.unwrap(), json!(""));
    assert_eq!(gc.get_activity_gear(5).await.unwrap(), json!(""));
}
