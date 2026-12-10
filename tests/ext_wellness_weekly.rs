//! Weekly and monthly stats (extensions). Weekly series are keyed by the last day and a number
//! of weeks, intensity minutes by two days, monthly steps by the last day and a number of
//! months; heart rate has no weekly series (404, `docs/endpoints.md`).

mod common;

use common::{day9, served, served_empty, served_status};
use garmin_connect::WeeklyStat;
use serde_json::json;

#[tokio::test]
async fn each_weekly_series_has_its_path() {
    let (server, gc) = served(json!({"ok": 1})).await;
    for (stat, segment) in [
        (WeeklyStat::Steps, "steps"),
        (WeeklyStat::Stress, "stress"),
        (WeeklyStat::Floors, "floors"),
        (WeeklyStat::Calories, "calories"),
        (WeeklyStat::Hydration, "hydration"),
    ] {
        check!(
            server,
            gc.get_weekly_stats(stat, day9(), 4),
            format!("/usersummary-service/stats/{segment}/weekly/2025-12-09/4"),
            None
        );
    }
    check!(
        server,
        gc.get_weekly_stats(WeeklyStat::Steps, None, 12),
        "/usersummary-service/stats/steps/weekly/2025-12-10/12",
        None
    );
}

#[tokio::test]
async fn intensity_minutes_and_monthly_steps_send_their_requests() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let start = "2025-11-01T12:00:00Z".parse().unwrap();
    check!(
        server,
        gc.get_weekly_intensity_minutes(start, day9()),
        "/usersummary-service/stats/im/weekly/2025-11-01/2025-12-09",
        None
    );
    check!(
        server,
        gc.get_weekly_intensity_minutes(start, None),
        "/usersummary-service/stats/im/weekly/2025-11-01/2025-12-10",
        None
    );
    check!(
        server,
        gc.get_monthly_steps(day9(), 3),
        "/usersummary-service/stats/steps/monthly/2025-12-09/3",
        None
    );
    check!(
        server,
        gc.get_monthly_steps(None, 6),
        "/usersummary-service/stats/steps/monthly/2025-12-10/6",
        None
    );
}

#[tokio::test]
async fn errors_name_the_method() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    let want = |n: &str| {
        format!("Error in {n}: ERROR: (500), Internal Server Error, {{\"error\":\"boom\"}}")
    };
    assert_eq!(
        gc.get_weekly_stats(WeeklyStat::Steps, None, 4)
            .await
            .unwrap_err()
            .to_string(),
        want("getWeeklyStats")
    );
    assert_eq!(
        gc.get_weekly_intensity_minutes(day9().unwrap(), None)
            .await
            .unwrap_err()
            .to_string(),
        want("getWeeklyIntensityMinutes")
    );
    assert_eq!(
        gc.get_monthly_steps(None, 3).await.unwrap_err().to_string(),
        want("getMonthlySteps")
    );
}

#[tokio::test]
async fn an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_empty().await;
    assert_eq!(
        gc.get_weekly_stats(WeeklyStat::Hydration, None, 4)
            .await
            .unwrap(),
        json!("")
    );
    assert_eq!(gc.get_monthly_steps(None, 3).await.unwrap(), json!(""));
}
