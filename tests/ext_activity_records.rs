//! Exercise sets and the personal records set in one activity (extensions). Garmin has no path
//! for an activity's records: they are picked from the full list by activity id. There is no
//! segments read: every candidate path answered 404 or 500 (`docs/endpoints.md`).

mod common;

use common::{client_for, fake_garmin, served, served_empty, served_status};
use serde_json::{json, Value};
use wiremock::matchers::{any, path};
use wiremock::{Mock, ResponseTemplate};

#[tokio::test]
async fn exercise_sets_send_the_confirmed_request() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_activity_exercise_sets(55),
        "/activity-service/activity/55/exerciseSets",
        None
    );
}

async fn records_server(records: Value) -> (wiremock::MockServer, garmin_connect::GarminConnect) {
    let server = fake_garmin().await;
    Mock::given(path("/userprofile-service/socialProfile"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"displayName": "test-display"})),
        )
        .mount(&server)
        .await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(records))
        .mount(&server)
        .await;
    let gc = client_for(&server).await;
    (server, gc)
}

#[tokio::test]
async fn the_records_of_an_activity_are_picked_from_the_full_list() {
    let all = json!([
        {"id": 1, "activityId": 55, "typeId": 3},
        {"id": 2, "activityId": 56, "typeId": 4},
        {"id": 3, "activityId": 55, "typeId": 5},
        {"id": 4, "activityId": null, "typeId": 6}
    ]);
    let (server, gc) = records_server(all).await;
    let got = gc.get_personal_records_for_activity(55).await.unwrap();
    assert_eq!(
        got,
        json!([
            {"id": 1, "activityId": 55, "typeId": 3},
            {"id": 3, "activityId": 55, "typeId": 5}
        ])
    );
    assert_eq!(
        gc.get_personal_records_for_activity(99).await.unwrap(),
        json!([])
    );
    let (method, path, _) = common::last_request(&server).await;
    assert_eq!(method, "GET");
    assert_eq!(
        path,
        "/personalrecord-service/personalrecord/prs/test-display"
    );
}

#[tokio::test]
async fn an_activity_id_of_zero_is_rejected_before_any_request() {
    let (server, gc) = served(json!({})).await;
    assert_eq!(
        gc.get_activity_exercise_sets(0)
            .await
            .unwrap_err()
            .to_string(),
        "Error in getActivityExerciseSets: Missing activityId"
    );
    assert_eq!(
        gc.get_personal_records_for_activity(0)
            .await
            .unwrap_err()
            .to_string(),
        "Error in getPersonalRecordsForActivity: Missing activityId"
    );
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn errors_name_the_method() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    assert_eq!(
        gc.get_activity_exercise_sets(5).await.unwrap_err().to_string(),
        "Error in getActivityExerciseSets: ERROR: (500), Internal Server Error, {\"error\":\"boom\"}"
    );
    let err = gc
        .get_personal_records_for_activity(5)
        .await
        .unwrap_err()
        .to_string();
    assert!(
        err.starts_with("Error in getPersonalRecordsForActivity: "),
        "{err}"
    );
}

#[tokio::test]
async fn an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_empty().await;
    assert_eq!(gc.get_activity_exercise_sets(5).await.unwrap(), json!(""));
}

/// Anything that is not a list (Garmin's empty answer) is passed on as it came.
#[tokio::test]
async fn an_answer_that_is_not_a_list_is_passed_on() {
    let (_server, gc) = records_server(json!("")).await;
    assert_eq!(
        gc.get_personal_records_for_activity(55).await.unwrap(),
        json!("")
    );
}
