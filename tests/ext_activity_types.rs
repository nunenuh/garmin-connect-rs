//! The activity types and event types Garmin knows (extensions).

mod common;

use common::{served, served_empty, served_status};
use serde_json::json;

#[tokio::test]
async fn each_read_sends_its_confirmed_request() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_activity_types(),
        "/activity-service/activity/activityTypes",
        None
    );
    check!(
        server,
        gc.get_activity_event_types(),
        "/activity-service/activity/eventTypes",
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
        gc.get_activity_types().await.unwrap_err().to_string(),
        want("getActivityTypes")
    );
    assert_eq!(
        gc.get_activity_event_types().await.unwrap_err().to_string(),
        want("getActivityEventTypes")
    );
}

#[tokio::test]
async fn an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_empty().await;
    assert_eq!(gc.get_activity_types().await.unwrap(), json!(""));
    assert_eq!(gc.get_activity_event_types().await.unwrap(), json!(""));
}
