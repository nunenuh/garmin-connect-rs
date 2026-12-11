//! The four reads that the writes need (gear as the newer service lists it, the favourite
//! courses, and an activity's track as an unsaved course). Their paths were confirmed against a
//! real account, so they are available without the `unverified-writes` feature.

mod common;

use common::{served, served_empty, served_status};
use serde_json::json;

const DASHED: &str = "0b9f1c2e-3d4a-4b5c-8d6e-7f8091a2b3c4";

#[tokio::test]
async fn the_v2_gear_reads_send_the_confirmed_paths() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_gear_list_v2(0, 20),
        "/gear-service/gear/v2/list",
        Some("start=0&limit=20")
    );
    check!(
        server,
        gc.get_gear_details_v2(DASHED),
        format!("/gear-service/gear/v2/{DASHED}"),
        None
    );
    // the undashed form of the same uuid is accepted by the check too
    gc.get_gear_details_v2("0b9f1c2e3d4a4b5c8d6e7f8091a2b3c4")
        .await
        .unwrap();
}

#[tokio::test]
async fn the_two_course_reads_send_the_confirmed_paths() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_course_favorites(),
        "/course-service/course/favorites",
        None
    );
    check!(
        server,
        gc.convert_activity_to_course(987654),
        "/course-service/course/convert/activity/987654",
        None
    );
}

#[tokio::test]
async fn bad_arguments_are_rejected_before_any_request() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let cases = vec![
        (
            "getGearDetailsV2",
            gc.get_gear_details_v2("nope").await.unwrap_err(),
        ),
        (
            "getGearDetailsV2",
            gc.get_gear_details_v2(&"g".repeat(32)).await.unwrap_err(),
        ),
        (
            "getGearDetailsV2",
            gc.get_gear_details_v2(&"g".repeat(36)).await.unwrap_err(),
        ),
        (
            "getGearDetailsV2",
            gc.get_gear_details_v2(&DASHED.replace('-', "_"))
                .await
                .unwrap_err(),
        ),
        (
            "getGearListV2",
            gc.get_gear_list_v2(-1, 20).await.unwrap_err(),
        ),
        (
            "getGearListV2",
            gc.get_gear_list_v2(0, 0).await.unwrap_err(),
        ),
        (
            "convertActivityToCourse",
            gc.convert_activity_to_course(0).await.unwrap_err(),
        ),
    ];
    for (name, err) in cases {
        assert!(
            err.to_string().starts_with(&format!("Error in {name}: ")),
            "{err}"
        );
    }
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "a bad argument sent a request"
    );
}

#[tokio::test]
async fn errors_name_the_method_and_an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    assert_eq!(
        gc.get_course_favorites().await.unwrap_err().to_string(),
        "Error in getCourseFavorites: ERROR: (500), Internal Server Error, {\"error\":\"boom\"}"
    );
    for (name, err) in [
        (
            "getGearListV2",
            gc.get_gear_list_v2(0, 20).await.unwrap_err(),
        ),
        (
            "getGearDetailsV2",
            gc.get_gear_details_v2(DASHED).await.unwrap_err(),
        ),
        (
            "convertActivityToCourse",
            gc.convert_activity_to_course(1).await.unwrap_err(),
        ),
    ] {
        assert!(
            err.to_string().starts_with(&format!("Error in {name}: ")),
            "{err}"
        );
    }
    let (_server, gc) = served_empty().await;
    assert_eq!(gc.get_course_favorites().await.unwrap(), json!(""));
    assert_eq!(gc.get_gear_list_v2(0, 20).await.unwrap(), json!(""));
}
