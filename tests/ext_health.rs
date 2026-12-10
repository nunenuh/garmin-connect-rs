//! Health reads that go beyond the JavaScript original (extensions): HRV, stress, Body Battery.
//! The paths were confirmed against a real account (`docs/endpoints.md`).

mod common;

use common::{day9, served, served_empty, served_status};
use serde_json::json;

#[tokio::test]
async fn hrv_stress_and_body_battery_send_the_confirmed_requests() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_hrv_data(day9()),
        "/hrv-service/hrv/2025-12-09",
        None
    );
    check!(
        server,
        gc.get_hrv_data(None),
        "/hrv-service/hrv/2025-12-10",
        None
    );
    check!(
        server,
        gc.get_stress_data(day9()),
        "/wellness-service/wellness/dailyStress/2025-12-09",
        None
    );
    check!(
        server,
        gc.get_body_battery(day9(), day9()),
        "/wellness-service/wellness/bodyBattery/reports/daily",
        Some("startDate=2025-12-09&endDate=2025-12-09")
    );
    check!(
        server,
        gc.get_body_battery(day9(), None),
        "/wellness-service/wellness/bodyBattery/reports/daily",
        Some("startDate=2025-12-09&endDate=2025-12-10")
    );
    check!(
        server,
        gc.get_body_battery_events(day9()),
        "/wellness-service/wellness/bodyBattery/events/2025-12-09",
        None
    );
}

#[tokio::test]
async fn errors_name_the_method() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    let cases = [
        ("getHrvData", gc.get_hrv_data(None).await),
        ("getStressData", gc.get_stress_data(None).await),
        ("getBodyBattery", gc.get_body_battery(None, None).await),
        (
            "getBodyBatteryEvents",
            gc.get_body_battery_events(None).await,
        ),
    ];
    for (name, got) in cases {
        let err = got.unwrap_err().to_string();
        assert_eq!(
            err,
            format!("Error in {name}: ERROR: (500), Internal Server Error, {{\"error\":\"boom\"}}")
        );
    }
}

/// Some days have nothing: Garmin answers with an empty body, which is an empty string (as
/// the original's reads give it).
#[tokio::test]
async fn an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_empty().await;
    assert_eq!(gc.get_hrv_data(None).await.unwrap(), json!(""));
}
