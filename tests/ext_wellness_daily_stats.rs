//! Daily stats series over a date range (extensions). There is no heart rate series: Garmin
//! answers 404 for it (`docs/endpoints.md`); resting heart rate has its own read.

mod common;

use common::{day9, served, served_empty, served_status};
use garmin_connect::DailyStat;
use serde_json::json;

#[tokio::test]
async fn each_series_has_its_path() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let end = Some("2025-12-10T08:00:00Z".parse().unwrap());
    for (stat, segment) in [
        (DailyStat::Steps, "steps"),
        (DailyStat::Stress, "stress"),
        (DailyStat::Hydration, "hydration"),
        (DailyStat::IntensityMinutes, "im"),
        (DailyStat::Calories, "calories"),
        (DailyStat::Floors, "floors"),
        (DailyStat::BodyBattery, "bodybattery"),
        (DailyStat::Respiration, "respiration"),
    ] {
        check!(
            server,
            gc.get_daily_stats(stat, day9().unwrap(), end),
            format!("/usersummary-service/stats/{segment}/daily/2025-12-09/2025-12-10"),
            None
        );
    }
}

#[tokio::test]
async fn no_end_means_today() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_daily_stats(DailyStat::Steps, day9().unwrap(), None),
        "/usersummary-service/stats/steps/daily/2025-12-09/2025-12-10",
        None
    );
}

#[tokio::test]
async fn errors_name_the_method() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    assert_eq!(
        gc.get_daily_stats(DailyStat::Steps, day9().unwrap(), None)
            .await
            .unwrap_err()
            .to_string(),
        "Error in getDailyStats: ERROR: (500), Internal Server Error, {\"error\":\"boom\"}"
    );
}

#[tokio::test]
async fn an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_empty().await;
    assert_eq!(
        gc.get_daily_stats(DailyStat::Floors, day9().unwrap(), None)
            .await
            .unwrap(),
        json!("")
    );
}
