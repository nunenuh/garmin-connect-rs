//! Gear reads (extensions). Paths confirmed against a real account (`docs/endpoints.md`).

mod common;

use common::{client_for, fake_garmin, served, served_empty, served_status};
use garmin_connect::GarminConnect;
use serde_json::json;
use wiremock::matchers::{any, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const UUID: &str = "1f2e3d4c-aaaa-bbbb-cccc-0123456789ab";

/// A server whose profile has a display name and a profile id; everything else is `{"ok": 1}`.
async fn with_profile() -> (MockServer, GarminConnect) {
    let server = fake_garmin().await;
    Mock::given(path("/userprofile-service/socialProfile"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "displayName": "test-display", "profileId": 4242
        })))
        .mount(&server)
        .await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": 1})))
        .mount(&server)
        .await;
    let gc = client_for(&server).await;
    (server, gc)
}

#[tokio::test]
async fn the_gear_list_is_keyed_by_the_profile_id_read_once() {
    let (server, gc) = with_profile().await;
    check!(
        server,
        gc.get_gear_list(),
        "/gear-service/gear/filterGear",
        Some("userProfilePk=4242")
    );
    check!(
        server,
        gc.get_gear_defaults(),
        "/gear-service/gear/user/4242/activityTypes",
        None
    );
    let reads = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| r.url.path() == "/userprofile-service/socialProfile")
        .count();
    assert_eq!(reads, 1);
}

#[tokio::test]
async fn gear_by_uuid() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_gear_details(UUID),
        format!("/gear-service/gear/{UUID}"),
        None
    );
    check!(
        server,
        gc.get_gear_stats(UUID),
        format!("/gear-service/gear/stats/{UUID}"),
        None
    );
    check!(
        server,
        gc.get_gear_activities(UUID, 10, 25),
        format!("/activitylist-service/activities/{UUID}/gear"),
        Some("start=10&limit=25")
    );
}

#[tokio::test]
async fn the_longest_accepted_uuid_is_64_characters() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let longest = "a".repeat(64);
    check!(
        server,
        gc.get_gear_details(&longest),
        format!("/gear-service/gear/{longest}"),
        None
    );
}

#[tokio::test]
async fn a_bad_uuid_is_refused_before_a_request() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let long = "a".repeat(65);
    for bad in ["", "a/b", "../x", "a b", "a?b=c", long.as_str()] {
        let err = gc.get_gear_details(bad).await.unwrap_err().to_string();
        assert!(
            err.starts_with("Error in getGearDetails: ") && err.contains("gear"),
            "{bad:?}: {err}"
        );
    }
    assert_eq!(
        gc.get_gear_stats("").await.unwrap_err().to_string(),
        "Error in getGearStats: Missing gearUuid"
    );
    assert_eq!(
        gc.get_gear_activities("x/y", 0, 1)
            .await
            .unwrap_err()
            .to_string(),
        "Error in getGearActivities: Invalid gearUuid"
    );
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_profile_without_an_id_is_named_in_the_error() {
    let (_server, gc) = served(json!({})).await;
    assert_eq!(
        gc.get_gear_list().await.unwrap_err().to_string(),
        "Error in getGearList: The profile has no profileId"
    );
}

#[tokio::test]
async fn errors_name_the_method_and_an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    assert_eq!(
        gc.get_gear_stats(UUID).await.unwrap_err().to_string(),
        "Error in getGearStats: ERROR: (500), Internal Server Error, {\"error\":\"boom\"}"
    );
    let (_server, gc) = served_empty().await;
    assert_eq!(gc.get_gear_details(UUID).await.unwrap(), json!(""));
}
