//! Splits, typed splits, laps and split summaries of one activity (extensions).

mod common;

use common::{served, served_empty, served_status};
use serde_json::json;

#[tokio::test]
async fn each_read_sends_its_confirmed_request() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_activity_splits(55),
        "/activity-service/activity/55/splits",
        None
    );
    check!(
        server,
        gc.get_activity_typed_splits(55),
        "/activity-service/activity/55/typedsplits",
        None
    );
    check!(
        server,
        gc.get_activity_laps(55),
        "/activity-service/activity/55/laps",
        None
    );
    check!(
        server,
        gc.get_activity_split_summaries(55),
        "/activity-service/activity/55/split_summaries",
        None
    );
}

#[tokio::test]
async fn an_activity_id_of_zero_is_rejected_before_any_request() {
    let (server, gc) = served(json!({})).await;
    for (name, got) in [
        ("getActivitySplits", gc.get_activity_splits(0).await),
        (
            "getActivityTypedSplits",
            gc.get_activity_typed_splits(0).await,
        ),
        ("getActivityLaps", gc.get_activity_laps(0).await),
        (
            "getActivitySplitSummaries",
            gc.get_activity_split_summaries(0).await,
        ),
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
        ("getActivitySplits", gc.get_activity_splits(5).await),
        (
            "getActivityTypedSplits",
            gc.get_activity_typed_splits(5).await,
        ),
        ("getActivityLaps", gc.get_activity_laps(5).await),
        (
            "getActivitySplitSummaries",
            gc.get_activity_split_summaries(5).await,
        ),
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
    assert_eq!(gc.get_activity_laps(5).await.unwrap(), json!(""));
}
