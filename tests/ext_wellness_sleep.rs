//! Sleep stats over a range, the scores in them, and naps (extensions). Garmin has no separate
//! sleep scores path (404, `docs/endpoints.md`): the scores are in the stats' `individualStats`.

mod common;

use common::{day9, served, served_empty, served_status};
use serde_json::json;

#[tokio::test]
async fn stats_and_naps_send_their_requests() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let start = "2025-12-01T12:00:00Z".parse().unwrap();
    check!(
        server,
        gc.get_sleep_stats(start, day9()),
        "/sleep-service/stats/sleep/daily/2025-12-01/2025-12-09",
        None
    );
    check!(
        server,
        gc.get_sleep_stats(start, None),
        "/sleep-service/stats/sleep/daily/2025-12-01/2025-12-10",
        None
    );
    check!(
        server,
        gc.get_naps(day9()),
        "/sleep-service/sleep/naps/2025-12-09",
        None
    );
    check!(
        server,
        gc.get_naps(None),
        "/sleep-service/sleep/naps/2025-12-10",
        None
    );
}

fn stats() -> serde_json::Value {
    json!({
        "overallStats": {"averageSleepScore": 80},
        "individualStats": [
            {"calendarDate": "2025-12-08", "values": {"sleepScore": 81, "sleepScoreQuality": "GOOD", "deepTime": 3600}},
            {"calendarDate": "2025-12-09", "values": {"sleepScore": null, "totalSleepTimeInSeconds": 0}},
            {"calendarDate": "2025-12-10"}
        ]
    })
}

#[tokio::test]
async fn the_scores_are_taken_from_the_stats() {
    let (server, gc) = served(stats()).await;
    let got = gc.get_sleep_scores(day9().unwrap(), day9()).await.unwrap();
    assert_eq!(
        got,
        json!([
            {"calendarDate": "2025-12-08", "sleepScore": 81, "sleepScoreQuality": "GOOD"},
            {"calendarDate": "2025-12-09", "sleepScore": null, "sleepScoreQuality": null},
            {"calendarDate": "2025-12-10", "sleepScore": null, "sleepScoreQuality": null}
        ])
    );
    let (_, path, _) = common::last_request(&server).await;
    assert_eq!(
        path,
        "/sleep-service/stats/sleep/daily/2025-12-09/2025-12-09"
    );
}

/// No `individualStats` is no scores; anything that is not an object (the empty answer) is
/// passed on.
#[tokio::test]
async fn an_answer_without_stats_has_no_scores() {
    let (_server, gc) = served(json!({"overallStats": {}})).await;
    assert_eq!(
        gc.get_sleep_scores(day9().unwrap(), None).await.unwrap(),
        json!([])
    );
    let (_server, gc) = served_empty().await;
    assert_eq!(
        gc.get_sleep_scores(day9().unwrap(), None).await.unwrap(),
        json!("")
    );
}

#[tokio::test]
async fn errors_name_the_method() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    let want = |n: &str| {
        format!("Error in {n}: ERROR: (500), Internal Server Error, {{\"error\":\"boom\"}}")
    };
    assert_eq!(
        gc.get_sleep_stats(day9().unwrap(), None)
            .await
            .unwrap_err()
            .to_string(),
        want("getSleepStats")
    );
    assert_eq!(
        gc.get_sleep_scores(day9().unwrap(), None)
            .await
            .unwrap_err()
            .to_string(),
        want("getSleepScores")
    );
    assert_eq!(
        gc.get_naps(None).await.unwrap_err().to_string(),
        want("getNaps")
    );
}

#[tokio::test]
async fn an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_empty().await;
    assert_eq!(gc.get_naps(None).await.unwrap(), json!(""));
    assert_eq!(
        gc.get_sleep_stats(day9().unwrap(), None).await.unwrap(),
        json!("")
    );
}
