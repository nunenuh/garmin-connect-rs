//! Personal records (extension). Path confirmed against a real account (`docs/endpoints.md`);
//! `?type=` is accepted by Garmin but answers the same list, so there is no record-types read.

mod common;

use common::{client_for, fake_garmin, served, served_status};
use garmin_connect::GarminConnect;
use serde_json::json;
use wiremock::matchers::{any, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn with_profile() -> (MockServer, GarminConnect) {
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
    (server, gc)
}

#[tokio::test]
async fn the_records_are_keyed_by_the_display_name() {
    let (server, gc) = with_profile().await;
    check!(
        server,
        gc.get_personal_records(),
        "/personalrecord-service/personalrecord/prs/test-display",
        None
    );
}

#[tokio::test]
async fn a_profile_without_a_display_name_is_named_in_the_error() {
    let (_server, gc) = served(json!({})).await;
    assert_eq!(
        gc.get_personal_records().await.unwrap_err().to_string(),
        "Error in getPersonalRecords: The profile has no displayName"
    );
}

#[tokio::test]
async fn errors_name_the_method() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    assert!(gc
        .get_personal_records()
        .await
        .unwrap_err()
        .to_string()
        .starts_with("Error in getPersonalRecords: "));
}
