//! The daily summary, floors and movement (extensions). Paths confirmed in
//! `docs/endpoints.md`. Garmin refuses `/dailyMovement` (403); the movement is the day's
//! `dailySummaryChart`, steps per interval.

mod common;

use common::{client_for, day9, fake_garmin, served, served_empty, served_status};
use serde_json::json;
use wiremock::matchers::{any, path};
use wiremock::{Mock, ResponseTemplate};

#[tokio::test]
async fn floors_read_the_day() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_floors(day9()),
        "/wellness-service/wellness/floorsChartData/daily/2025-12-09",
        None
    );
    check!(
        server,
        gc.get_floors(None),
        "/wellness-service/wellness/floorsChartData/daily/2025-12-10",
        None
    );
}

/// The summary and the movement are keyed by the profile's display name, read once and kept.
#[tokio::test]
async fn summary_and_movement_use_the_display_name_and_read_the_profile_once() {
    let server = fake_garmin().await;
    Mock::given(path("/userprofile-service/socialProfile"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"displayName": "test-display"})),
        )
        .mount(&server)
        .await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": 1})))
        .mount(&server)
        .await;
    let gc = client_for(&server).await;
    check!(
        server,
        gc.get_user_summary(day9()),
        "/usersummary-service/usersummary/daily/test-display",
        Some("calendarDate=2025-12-09")
    );
    check!(
        server,
        gc.get_daily_movement(day9()),
        "/wellness-service/wellness/dailySummaryChart/test-display",
        Some("date=2025-12-09")
    );
    check!(
        server,
        gc.get_user_summary(None),
        "/usersummary-service/usersummary/daily/test-display",
        Some("calendarDate=2025-12-10")
    );
    let profile_reads = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| r.url.path() == "/userprofile-service/socialProfile")
        .count();
    assert_eq!(profile_reads, 1);
}

#[tokio::test]
async fn a_profile_without_a_display_name_is_named_in_the_error() {
    let (_server, gc) = served(json!({})).await;
    assert_eq!(
        gc.get_user_summary(None).await.unwrap_err().to_string(),
        "Error in getUserSummary: The profile has no displayName"
    );
}

#[tokio::test]
async fn errors_name_the_method() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    assert_eq!(
        gc.get_floors(None).await.unwrap_err().to_string(),
        "Error in getFloors: ERROR: (500), Internal Server Error, {\"error\":\"boom\"}"
    );
}

#[tokio::test]
async fn an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_empty().await;
    assert_eq!(gc.get_floors(None).await.unwrap(), json!(""));
}
