//! `getDailyHydration` and `updateHydrationLogOunces` from
//! `dist/garmin/GarminConnect.js:499-580`
//! (garmin-connect 1.6.2), checked against the golden captures.

mod common;

use chrono::{DateTime, FixedOffset, Utc};
use garmin_connect::clock::Clock;
use garmin_connect::token::{OAuth1Token, OAuth2Token};
use garmin_connect::{Credentials, GarminConnect};
use serde_json::{json, Value};
use std::sync::Arc;
use wiremock::matchers::path_regex;
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Frozen at 2025-12-10T00:00:00Z in UTC, like the captures.
struct Frozen;
impl Clock for Frozen {
    fn nonce(&self) -> String {
        "n".into()
    }
    fn timestamp(&self) -> u64 {
        0
    }
    fn now_ms(&self) -> i64 {
        1765324800000
    }
    fn offset_at(&self, _ms: i64) -> FixedOffset {
        FixedOffset::east_opt(0).unwrap()
    }
}

fn golden(name: &str) -> Value {
    let p = format!("{}/tests/golden/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn at(iso: &str) -> Option<DateTime<Utc>> {
    Some(iso.parse().unwrap())
}

/// A client with tokens, and one answer each for the hydration read, the profile and the log.
async fn fake(
    read: ResponseTemplate,
    profile: ResponseTemplate,
    log: ResponseTemplate,
) -> (MockServer, GarminConnect) {
    let server = common::fake_garmin().await;
    Mock::given(path_regex(
        "^/usersummary-service/usersummary/hydration/allData/",
    ))
    .respond_with(read)
    .mount(&server)
    .await;
    Mock::given(path_regex("^/userprofile-service/socialProfile$"))
        .respond_with(profile)
        .mount(&server)
        .await;
    Mock::given(path_regex(
        "^/usersummary-service/usersummary/hydration/log$",
    ))
    .respond_with(log)
    .mount(&server)
    .await;
    let gc = GarminConnect::builder(Credentials::new("u", "p"))
        .base_urls(
            &server.uri(),
            &server.uri(),
            "https://connect.garmin.com/modern",
        )
        .clock(Arc::new(Frozen))
        .build()
        .unwrap();
    let o1 = json!({"oauth_token": "OT1", "oauth_token_secret": "OS1"});
    let o2 = json!({"access_token": "AT1", "refresh_token": "RT1", "expires_in": 3600});
    gc.load_token(
        OAuth1Token::from_map(o1.as_object().unwrap().clone()),
        OAuth2Token::from_map(o2.as_object().unwrap().clone()),
    )
    .await;
    (server, gc)
}

fn json_ok(v: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(v)
}

fn read_ok() -> ResponseTemplate {
    json_ok(json!({"calendarDate": "2025-12-10", "valueInML": 2500, "goalInML": 2800}))
}

fn profile_ok() -> ResponseTemplate {
    json_ok(json!({"displayName": "test-display", "profileId": 42}))
}

fn log_ok() -> ResponseTemplate {
    json_ok(json!({"status": "logged"}))
}

fn empty() -> ResponseTemplate {
    ResponseTemplate::new(200)
        .insert_header("content-type", "application/json")
        .set_body_string("")
}

fn boom() -> ResponseTemplate {
    ResponseTemplate::new(500).set_body_json(json!({"error": "boom"}))
}

const T: &str = "2025-12-10T04:05:06.789Z";

/// Every request the server saw, as (method, path, body text), against the capture's.
async fn requests_match(server: &MockServer, scenario: &str) {
    let g = golden(scenario);
    let got = server.received_requests().await.unwrap();
    let want = g["requests"].as_array().unwrap();
    assert_eq!(got.len(), want.len(), "{scenario}: request count");
    for (r, w) in got.iter().zip(want) {
        assert_eq!(r.method.as_str(), w["method"], "{scenario}");
        assert_eq!(r.url.path(), w["path"], "{scenario}");
        assert_eq!(
            String::from_utf8(r.body.clone()).unwrap(),
            w["body_utf8"].as_str().unwrap_or(""),
            "{scenario}: body"
        );
    }
}

/// Ounces equal the capture to the last bit (millilitres * 0.033814).
#[tokio::test]
async fn hydration_read_returns_ounces_exactly() {
    let (server, gc) = fake(read_ok(), profile_ok(), log_ok()).await;
    let ounces = gc.get_daily_hydration(None).await.unwrap();
    assert_eq!(
        ounces.to_bits(),
        golden("get_daily_hydration")["result"]
            .as_f64()
            .unwrap()
            .to_bits()
    );
    requests_match(&server, "get_daily_hydration").await;
}

#[tokio::test]
async fn hydration_read_for_a_given_date() {
    let (server, gc) = fake(read_ok(), profile_ok(), log_ok()).await;
    gc.get_daily_hydration(at("2025-12-09T23:30:00Z"))
        .await
        .unwrap();
    requests_match(&server, "get_daily_hydration_given_date").await;
}

/// `!valueInML` is true for 0 and for a missing value: an error, not 0 oz.
#[tokio::test]
async fn hydration_read_rejects_zero_missing_and_empty() {
    let cases = [
        (
            json_ok(json!({"valueInML": 0, "goalInML": 2800})),
            "get_daily_hydration_zero",
        ),
        (
            json_ok(json!({"goalInML": 2800})),
            "get_daily_hydration_no_value",
        ),
        (empty(), "get_daily_hydration_empty"),
        (boom(), "get_daily_hydration_500"),
    ];
    for (read, scenario) in cases {
        let (_server, gc) = fake(read, profile_ok(), log_ok()).await;
        let err = gc.get_daily_hydration(None).await.unwrap_err();
        assert_eq!(err.to_string(), golden(scenario)["error"], "{scenario}");
    }
}

/// JavaScript multiplies the string `"250"` as a number.
#[tokio::test]
async fn hydration_read_takes_a_numeric_string_like_javascript() {
    let (_server, gc) = fake(json_ok(json!({"valueInML": "250"})), profile_ok(), log_ok()).await;
    let ounces = gc.get_daily_hydration(None).await.unwrap();
    assert_eq!(
        ounces.to_bits(),
        golden("get_daily_hydration_string")["result"]
            .as_f64()
            .unwrap()
            .to_bits()
    );
}

/// The profile is read first, then the log is PUT; both match the capture byte for byte.
#[tokio::test]
async fn hydration_log_bodies_match_the_captures() {
    let cases = [
        ("update_hydration_16oz", Some(T), 16.0),
        (
            "update_hydration_fraction",
            Some("2025-12-09T23:30:00.123Z"),
            12.5,
        ),
        ("update_hydration_default_date", None, 8.0),
        ("update_hydration_zero", Some(T), 0.0),
        ("update_hydration_nan", Some(T), f64::NAN),
    ];
    for (scenario, date, oz) in cases {
        let (server, gc) = fake(read_ok(), profile_ok(), log_ok()).await;
        let got = gc
            .update_hydration_log_ounces(date.and_then(at), oz)
            .await
            .unwrap();
        assert_eq!(got, golden(scenario)["result"], "{scenario}");
        requests_match(&server, scenario).await;
    }
}

/// `JSON.stringify` drops an undefined `profileId` and keeps a null one.
#[tokio::test]
async fn hydration_log_handles_a_missing_or_null_profile_id() {
    let cases = [
        (
            json_ok(json!({"displayName": "test-display"})),
            "update_hydration_no_profile_id",
        ),
        (
            json_ok(json!({"displayName": "test-display", "profileId": null})),
            "update_hydration_null_profile_id",
        ),
    ];
    for (profile, scenario) in cases {
        let (server, gc) = fake(read_ok(), profile, log_ok()).await;
        gc.update_hydration_log_ounces(at(T), 16.0).await.unwrap();
        requests_match(&server, scenario).await;
    }
}

#[tokio::test]
async fn hydration_log_errors_are_wrapped_and_a_failed_profile_stops_the_log() {
    let (server, gc) = fake(read_ok(), boom(), log_ok()).await;
    let err = gc
        .update_hydration_log_ounces(at(T), 16.0)
        .await
        .unwrap_err();
    assert_eq!(
        err.to_string(),
        golden("update_hydration_profile_500")["error"]
    );
    requests_match(&server, "update_hydration_profile_500").await;

    let (server, gc) = fake(read_ok(), profile_ok(), boom()).await;
    let err = gc
        .update_hydration_log_ounces(at(T), 16.0)
        .await
        .unwrap_err();
    assert_eq!(err.to_string(), golden("update_hydration_put_500")["error"]);
    requests_match(&server, "update_hydration_put_500").await;
}

/// `true` is 1 and text is `NaN` to the multiplication (a capture's `null`).
#[tokio::test]
async fn hydration_read_coerces_booleans_and_text_like_javascript() {
    let (_server, gc) = fake(json_ok(json!({"valueInML": true})), profile_ok(), log_ok()).await;
    let ounces = gc.get_daily_hydration(None).await.unwrap();
    assert_eq!(
        ounces.to_bits(),
        golden("get_daily_hydration_true")["result"]
            .as_f64()
            .unwrap()
            .to_bits()
    );

    let (_server, gc) = fake(json_ok(json!({"valueInML": "abc"})), profile_ok(), log_ok()).await;
    assert!(gc.get_daily_hydration(None).await.unwrap().is_nan());
    assert!(golden("get_daily_hydration_text")["result"].is_null());
}

/// An exponent string is read as a number (`"1e3"` is 1000).
#[tokio::test]
async fn hydration_read_takes_an_exponent_string() {
    let (_server, gc) = fake(json_ok(json!({"valueInML": "1e3"})), profile_ok(), log_ok()).await;
    assert_eq!(
        gc.get_daily_hydration(None).await.unwrap().to_bits(),
        golden("get_daily_hydration_exp")["result"]
            .as_f64()
            .unwrap()
            .to_bits()
    );
}
