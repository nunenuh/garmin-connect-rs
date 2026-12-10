//! Activity search with filters and the previous and next activity (extensions). Paths and
//! filters confirmed in `docs/endpoints.md`.

mod common;

use common::{day9, last_request, served, served_empty, served_status};
use garmin_connect::ActivityFilters;
use serde_json::json;

#[tokio::test]
async fn search_sends_paging_and_only_the_filters_given() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.search_activities(0, 20, &ActivityFilters::default()),
        "/activitylist-service/activities/search/activities",
        Some("start=0&limit=20")
    );
    let filters = ActivityFilters {
        activity_type: Some("running".into()),
        sub_activity_type: Some("trail_running".into()),
        start_date: day9(),
        end_date: Some("2025-12-10T08:00:00Z".parse().unwrap()),
        ascending: true,
        search: Some("long run".into()),
    };
    check!(
        server,
        gc.search_activities(40, 10, &filters),
        "/activitylist-service/activities/search/activities",
        Some("start=40&limit=10&activityType=running&subActivityType=trail_running&startDate=2025-12-09&endDate=2025-12-10&sortOrder=asc&search=long+run")
    );
}

/// Descending is Garmin's default, so it is not sent.
#[tokio::test]
async fn newest_first_sends_no_sort_order() {
    let (server, gc) = served(json!([])).await;
    gc.search_activities(0, 5, &ActivityFilters::default())
        .await
        .unwrap();
    let (_, _, query) = last_request(&server).await;
    assert!(!query.unwrap().contains("sortOrder"));
}

/// The older activity is `prev` and the newer one `next`; the answers come back under those
/// names, and an end of the list is the `null` Garmin sends.
#[tokio::test]
async fn adjacent_activities_read_prev_and_next() {
    let (server, gc) = served(json!({"activityId": 7})).await;
    let got = gc.get_adjacent_activities(55).await.unwrap();
    assert_eq!(
        got,
        json!({"previous": {"activityId": 7}, "next": {"activityId": 7}})
    );
    let paths: Vec<String> = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| r.url.path().to_owned())
        .collect();
    assert_eq!(
        paths,
        [
            "/activity-service/activity/55/prev",
            "/activity-service/activity/55/next"
        ]
    );
}

#[tokio::test]
async fn adjacent_activities_keep_a_null_end() {
    let (_server, gc) = served(json!({"activityId": null})).await;
    let got = gc.get_adjacent_activities(55).await.unwrap();
    assert_eq!(got["next"]["activityId"], json!(null));
}

#[tokio::test]
async fn an_activity_id_of_zero_is_rejected_before_any_request() {
    let (server, gc) = served(json!({})).await;
    let err = gc.get_adjacent_activities(0).await.unwrap_err().to_string();
    assert_eq!(err, "Error in getAdjacentActivities: Missing activityId");
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn errors_name_the_method() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    let want = |n: &str| {
        format!("Error in {n}: ERROR: (500), Internal Server Error, {{\"error\":\"boom\"}}")
    };
    assert_eq!(
        gc.search_activities(0, 1, &ActivityFilters::default())
            .await
            .unwrap_err()
            .to_string(),
        want("searchActivities")
    );
    assert_eq!(
        gc.get_adjacent_activities(5).await.unwrap_err().to_string(),
        want("getAdjacentActivities")
    );
}

#[tokio::test]
async fn an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_empty().await;
    assert_eq!(
        gc.search_activities(0, 1, &ActivityFilters::default())
            .await
            .unwrap(),
        json!("")
    );
}
