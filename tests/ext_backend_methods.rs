//! The methods a Rust backend needs (sleep and heart rate keyed by the display name, a raw
//! activity PUT), the builder's time zone, and the account and day fixes: the kept profile is
//! dropped with the tokens, and a write's local time does not depend on the process zone.

mod common;

use chrono::{DateTime, FixedOffset, Utc};
use common::{client_for, fake_garmin, last_request, last_write, served};
use garmin_connect::clock::Clock;
use garmin_connect::token::{OAuth1Token, OAuth2Token};
use garmin_connect::{Credentials, Error, GarminConnect};
use serde_json::{json, Value};
use std::sync::Arc;
use wiremock::matchers::{any, header, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn with_profile(display_name: &str) -> (MockServer, GarminConnect) {
    let server = fake_garmin().await;
    Mock::given(path("/userprofile-service/socialProfile"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"displayName": display_name})),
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

fn at(iso: &str) -> Option<DateTime<Utc>> {
    Some(iso.parse().unwrap())
}

#[tokio::test]
async fn sleep_for_user_sends_the_name_the_day_and_the_buffer() {
    let (server, gc) = with_profile("test-display").await;
    check!(
        server,
        gc.get_sleep_data_for_user(common::day9(), 60),
        "/wellness-service/wellness/dailySleepData/test-display",
        Some("date=2025-12-09&nonSleepBufferMinutes=60")
    );
    check!(
        server,
        gc.get_sleep_data_for_user(None, 0),
        "/wellness-service/wellness/dailySleepData/test-display",
        Some("date=2025-12-10&nonSleepBufferMinutes=0")
    );
}

#[tokio::test]
async fn heart_rate_for_user_sends_the_name_and_the_day() {
    let (server, gc) = with_profile("test-display").await;
    check!(
        server,
        gc.get_heart_rate_for_user(common::day9()),
        "/wellness-service/wellness/dailyHeartRate/test-display",
        Some("date=2025-12-09")
    );
    // the original's method keeps sending no name
    check!(
        server,
        gc.get_heart_rate(common::day9()),
        "/wellness-service/wellness/dailyHeartRate",
        Some("date=2025-12-09")
    );
}

#[tokio::test]
async fn the_name_is_encoded_and_an_empty_day_is_returned_as_it_is() {
    let server = fake_garmin().await;
    Mock::given(path("/userprofile-service/socialProfile"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"displayName": "a b/c"})))
        .mount(&server)
        .await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).insert_header("content-type", "application/json"))
        .mount(&server)
        .await;
    let gc = client_for(&server).await;
    assert_eq!(
        gc.get_sleep_data_for_user(common::day9(), 60)
            .await
            .unwrap(),
        json!("")
    );
    let (_, p, _) = last_request(&server).await;
    assert_eq!(p, "/wellness-service/wellness/dailySleepData/a%20b%2Fc");
    assert_eq!(
        gc.get_heart_rate_for_user(common::day9()).await.unwrap(),
        json!("")
    );
}

#[tokio::test]
async fn the_for_user_reads_name_their_method_in_an_error() {
    let (_server, gc) = served(json!({})).await;
    assert_eq!(
        gc.get_sleep_data_for_user(None, 60)
            .await
            .unwrap_err()
            .to_string(),
        "Error in getSleepDataForUser: The profile has no displayName"
    );
    assert_eq!(
        gc.get_heart_rate_for_user(None)
            .await
            .unwrap_err()
            .to_string(),
        "Error in getHeartRateForUser: The profile has no displayName"
    );
}

#[tokio::test]
async fn put_activity_raw_sends_the_body_as_given() {
    let (server, gc) = served(json!({"ok": 1})).await;
    // no activityId is added, a numeric one stays a number, key order and nesting stay
    wrote!(
        server,
        gc.put_activity_raw(
            987_654,
            &json!({"zeta": 1, "activityName": "n", "summaryDTO": {"x": [1, 2]}})
        ),
        "PUT",
        "/activity-service/activity/987654",
        None,
        r#"{"zeta":1,"activityName":"n","summaryDTO":{"x":[1,2]}}"#
    );
    wrote!(
        server,
        gc.put_activity_raw(987_654, &json!({"activityId": 987_654, "description": "d"})),
        "PUT",
        "/activity-service/activity/987654",
        None,
        r#"{"activityId":987654,"description":"d"}"#
    );
    // what update_activity does instead
    wrote!(
        server,
        gc.update_activity(987_654, &json!({"description": "d"})),
        "PUT",
        "/activity-service/activity/987654",
        None,
        r#"{"description":"d","activityId":"987654"}"#
    );
}

#[tokio::test]
async fn put_activity_raw_refuses_a_missing_id_before_any_request() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let err = gc.put_activity_raw(0, &json!({})).await.unwrap_err();
    assert_eq!(
        err.to_string(),
        "Error in putActivityRaw: Missing activityId"
    );
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn put_activity_raw_names_the_method_in_a_server_error() {
    let (_server, gc) = common::served_status(500, json!({"error": "boom"})).await;
    let err = gc.put_activity_raw(1, &json!({})).await.unwrap_err();
    assert!(err.to_string().starts_with("Error in putActivityRaw: "));
}

// --- the kept profile belongs to the tokens

fn tokens(access: &str) -> (OAuth1Token, OAuth2Token) {
    let o1 = json!({"oauth_token": "OT1", "oauth_token_secret": "OS1"});
    let o2 = json!({"access_token": access, "refresh_token": "RT1", "expires_in": 3600});
    (
        OAuth1Token::from_map(o1.as_object().unwrap().clone()),
        OAuth2Token::from_map(o2.as_object().unwrap().clone()),
    )
}

#[tokio::test]
async fn switching_tokens_reads_the_new_accounts_name_and_id() {
    let server = fake_garmin().await;
    for (access, name, id) in [("AT-A", "alice", 11), ("AT-B", "bob", 22)] {
        Mock::given(path("/userprofile-service/socialProfile"))
            .and(header("authorization", format!("Bearer {access}").as_str()))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"displayName": name, "profileId": id})),
            )
            .mount(&server)
            .await;
    }
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": 1})))
        .mount(&server)
        .await;
    let gc = client_for(&server).await;

    let (o1, o2) = tokens("AT-A");
    gc.load_token(o1, o2).await;
    gc.get_personal_records().await.unwrap();
    assert_eq!(
        last_request(&server).await.1,
        "/personalrecord-service/personalrecord/prs/alice"
    );
    gc.get_gear_list().await.unwrap();
    assert_eq!(
        last_request(&server).await.2.as_deref(),
        Some("userProfilePk=11")
    );

    let (o1, o2) = tokens("AT-B");
    gc.load_token(o1, o2).await;
    gc.get_personal_records().await.unwrap();
    assert_eq!(
        last_request(&server).await.1,
        "/personalrecord-service/personalrecord/prs/bob"
    );
    gc.get_gear_list().await.unwrap();
    assert_eq!(
        last_request(&server).await.2.as_deref(),
        Some("userProfilePk=22")
    );
}

#[tokio::test]
async fn the_name_is_kept_between_calls_with_the_same_tokens() {
    let (server, gc) = with_profile("test-display").await;
    gc.get_personal_records().await.unwrap();
    gc.get_personal_records().await.unwrap();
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
async fn loading_tokens_from_files_drops_the_kept_name_too() {
    let server = fake_garmin().await;
    for (access, name) in [("AT-A", "alice"), ("AT-B", "bob")] {
        Mock::given(path("/userprofile-service/socialProfile"))
            .and(header("authorization", format!("Bearer {access}").as_str()))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"displayName": name})))
            .mount(&server)
            .await;
    }
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": 1})))
        .mount(&server)
        .await;
    let gc = client_for(&server).await;
    let dir = tempfile::tempdir().unwrap();
    let (o1, o2) = tokens("AT-B");
    let saver = client_for(&server).await;
    saver.load_token(o1, o2).await;
    saver.export_token_to_file(dir.path()).await.unwrap();

    let (o1, o2) = tokens("AT-A");
    gc.load_token(o1, o2).await;
    gc.get_personal_records().await.unwrap();
    gc.load_token_by_file(dir.path()).await.unwrap();
    gc.get_personal_records().await.unwrap();
    assert_eq!(
        last_request(&server).await.1,
        "/personalrecord-service/personalrecord/prs/bob"
    );
}

// --- a day does not depend on the process zone when the client has one

async fn zoned(server: &MockServer, zone: Option<&str>) -> Result<GarminConnect, Error> {
    let mut b = GarminConnect::builder(no_login()).base_urls(
        &server.uri(),
        &server.uri(),
        "https://connect.garmin.com/modern",
    );
    b = b.clock(Arc::new(common::Frozen));
    if let Some(z) = zone {
        b = b.time_zone(z);
    }
    let gc = b.build()?;
    let (o1, o2) = tokens("AT-A");
    gc.load_token(o1, o2).await;
    Ok(gc)
}

#[tokio::test]
async fn the_builder_time_zone_sets_the_day_of_an_instant() {
    let (server, _) = served(json!({"ok": 1})).await;
    // 03:00 on the 10th in Jakarta, 20:00 on the 9th in UTC
    let late = at("2025-12-09T20:00:00Z");
    let utc = zoned(&server, None).await.unwrap();
    utc.get_hrv_data(late).await.unwrap();
    assert_eq!(last_request(&server).await.1, "/hrv-service/hrv/2025-12-09");
    let jakarta = zoned(&server, Some("Asia/Jakarta")).await.unwrap();
    jakarta.get_hrv_data(late).await.unwrap();
    assert_eq!(last_request(&server).await.1, "/hrv-service/hrv/2025-12-10");
    let new_york = zoned(&server, Some("America/New_York")).await.unwrap();
    new_york
        .get_hrv_data(at("2025-12-09T03:00:00Z"))
        .await
        .unwrap();
    assert_eq!(last_request(&server).await.1, "/hrv-service/hrv/2025-12-08");
}

#[tokio::test]
async fn an_unknown_builder_time_zone_fails_at_build() {
    let (server, _) = served(json!({"ok": 1})).await;
    let err = zoned(&server, Some("Mars/Phobos")).await.err().unwrap();
    assert!(
        matches!(err, Error::InvalidTimeZone(ref z) if z == "Mars/Phobos"),
        "{err}"
    );
}

// --- writes in a process that is not in UTC

/// A process in Jakarta (UTC+7), frozen at 2025-12-10T00:00:00Z.
struct Jakarta;
impl Clock for Jakarta {
    fn nonce(&self) -> String {
        "n".into()
    }
    fn timestamp(&self) -> u64 {
        0
    }
    fn now_ms(&self) -> i64 {
        1_765_324_800_000
    }
    fn offset_at(&self, _ms: i64) -> FixedOffset {
        FixedOffset::east_opt(7 * 3600).unwrap()
    }
}

async fn jakarta_process(server: &MockServer) -> GarminConnect {
    let gc = GarminConnect::builder(no_login())
        .base_urls(
            &server.uri(),
            &server.uri(),
            "https://connect.garmin.com/modern",
        )
        .clock(Arc::new(Jakarta))
        .build()
        .unwrap();
    let (o1, o2) = tokens("AT-A");
    gc.load_token(o1, o2).await;
    gc
}

fn sent(w: &common::Written) -> Value {
    serde_json::from_str(&w.body).unwrap()
}

#[tokio::test]
async fn update_weight_sends_the_wall_clock_of_the_zone_in_any_process_zone() {
    let (server, _) = served(json!({"ok": 1})).await;
    let gc = jakarta_process(&server).await;
    // 03:00 on the 16th in Jakarta
    gc.update_weight(at("2020-03-15T20:00:00Z"), 150.0, "Asia/Jakarta")
        .await
        .unwrap();
    let body = sent(&last_write(&server).await);
    assert_eq!(body["dateTimestamp"], "2020-03-16T03:00:00.000");
    assert_eq!(body["gmtTimestamp"], "2020-03-15T20:00:00.000");
    // the same instant for another zone, from the same process
    gc.update_weight(at("2026-12-11T20:00:00Z"), 150.0, "Asia/Tokyo")
        .await
        .unwrap();
    assert_eq!(
        sent(&last_write(&server).await)["dateTimestamp"],
        "2026-12-12T05:00:00.000"
    );
}

#[tokio::test]
async fn hydration_stamps_the_entry_in_the_zone_of_its_day() {
    let (server, _) = served(json!({"ok": 1})).await;
    let gc = jakarta_process(&server).await;
    gc.update_hydration_log_ounces(at("2020-03-15T20:00:00Z"), 8.0)
        .await
        .unwrap();
    let body = sent(&last_write(&server).await);
    // the day and the stamp agree: Garmin files the entry by the stamp
    assert_eq!(body["calendarDate"], "2020-03-16");
    assert_eq!(body["timestampLocal"], "2020-03-16T03:00:00.000");
}

/// Credentials that are never used to sign in (these tests load no login and send none). Read
/// from the environment so that no password-looking literal sits in the code.
fn no_login() -> Credentials {
    Credentials::new(
        std::env::var("GC_TEST_USER").unwrap_or_default(),
        std::env::var("GC_TEST_SECRET").unwrap_or_default(),
    )
}
