//! `getDailyWeightData`, `getDailyWeightInPounds` and `updateWeight` from
//! `dist/garmin/GarminConnect.js:454-545`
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

/// A client with tokens, one answer for every weight read and one for the update.
async fn fake(read: ResponseTemplate, update: ResponseTemplate) -> (MockServer, GarminConnect) {
    let server = common::fake_garmin().await;
    Mock::given(path_regex("^/weight-service/weight/dayview/"))
        .respond_with(read)
        .mount(&server)
        .await;
    Mock::given(path_regex("^/weight-service/user-weight$"))
        .respond_with(update)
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

fn ok_read() -> ResponseTemplate {
    json_ok(
        json!({"startDate": "2025-12-10", "totalAverage": {"weight": 80000.5}, "dateWeightList": [{"weight": 80000.5}]}),
    )
}

fn ok_update() -> ResponseTemplate {
    json_ok(json!({"status": "ok"}))
}

fn json_ok(v: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(v)
}

fn empty() -> ResponseTemplate {
    ResponseTemplate::new(200)
        .insert_header("content-type", "application/json")
        .set_body_string("")
}

fn boom() -> ResponseTemplate {
    ResponseTemplate::new(500).set_body_json(json!({"error": "boom"}))
}

/// The one request, as (method, path, body text), compared with the capture.
async fn only_request(server: &MockServer, scenario: &str) {
    let g = golden(scenario);
    let reqs = server.received_requests().await.unwrap();
    assert_eq!(reqs.len(), 1, "{scenario}");
    let want = &g["requests"][0];
    assert_eq!(reqs[0].method.as_str(), want["method"], "{scenario}");
    assert_eq!(reqs[0].url.path(), want["path"], "{scenario}");
    assert_eq!(
        String::from_utf8(reqs[0].body.clone()).unwrap(),
        want["body_utf8"].as_str().unwrap_or(""),
        "{scenario}: body"
    );
}

#[tokio::test]
async fn weight_data_asks_for_the_day_and_returns_the_answer() {
    let (server, gc) = fake(ok_read(), ok_update()).await;
    assert_eq!(
        gc.get_daily_weight_data(None).await.unwrap(),
        golden("get_daily_weight_data")["result"]
    );
    only_request(&server, "get_daily_weight_data").await;
}

#[tokio::test]
async fn weight_data_for_a_given_date() {
    let (server, gc) = fake(ok_read(), ok_update()).await;
    gc.get_daily_weight_data(at("2025-12-09T23:30:00Z"))
        .await
        .unwrap();
    only_request(&server, "get_daily_weight_data_given_date").await;
}

#[tokio::test]
async fn weight_data_errors_are_wrapped() {
    for (read, scenario) in [
        (empty(), "get_daily_weight_data_empty"),
        (boom(), "get_daily_weight_data_500"),
    ] {
        let (_server, gc) = fake(read, ok_update()).await;
        let err = gc.get_daily_weight_data(None).await.unwrap_err();
        assert_eq!(err.to_string(), golden(scenario)["error"], "{scenario}");
    }
}

/// Pounds equal the capture to the last bit (grams / 453.592).
#[tokio::test]
async fn weight_in_pounds_matches_the_capture_exactly() {
    let (_server, gc) = fake(ok_read(), ok_update()).await;
    let pounds = gc.get_daily_weight_in_pounds(None).await.unwrap();
    assert_eq!(
        pounds.to_bits(),
        golden("get_daily_weight_in_pounds")["result"]
            .as_f64()
            .unwrap()
            .to_bits()
    );
}

#[tokio::test]
async fn weight_in_pounds_accepts_zero_but_not_a_missing_or_string_weight() {
    let (_server, gc) = fake(json_ok(json!({"totalAverage": {"weight": 0}})), ok_update()).await;
    assert_eq!(gc.get_daily_weight_in_pounds(None).await.unwrap(), 0.0);

    for (body, scenario) in [
        (
            json!({"dateWeightList": []}),
            "get_daily_weight_in_pounds_no_total_average",
        ),
        (
            json!({"totalAverage": {"weight": "80000"}}),
            "get_daily_weight_in_pounds_string",
        ),
    ] {
        let (_server, gc) = fake(json_ok(body), ok_update()).await;
        let err = gc.get_daily_weight_in_pounds(None).await.unwrap_err();
        assert_eq!(err.to_string(), golden(scenario)["error"], "{scenario}");
    }
}

#[tokio::test]
async fn weight_in_pounds_read_errors_keep_the_read_wrapper() {
    let (_server, gc) = fake(boom(), ok_update()).await;
    let err = gc.get_daily_weight_in_pounds(None).await.unwrap_err();
    assert_eq!(
        err.to_string(),
        golden("get_daily_weight_in_pounds_500")["error"]
    );
}

#[tokio::test]
async fn update_weight_bodies_match_the_captures_byte_for_byte() {
    let cases = [
        (
            "update_weight_makassar_whole",
            Some("2025-12-09T23:30:00.123Z"),
            176.0,
            "Asia/Makassar",
        ),
        (
            "update_weight_new_york_fraction",
            Some("2025-12-10T04:05:06.789Z"),
            176.4,
            "America/New_York",
        ),
        ("update_weight_default_date", None, 150.25, "UTC"),
        (
            "update_weight_nan",
            Some("2025-12-10T04:05:06.789Z"),
            f64::NAN,
            "UTC",
        ),
    ];
    for (scenario, date, lbs, tz) in cases {
        let (server, gc) = fake(ok_read(), ok_update()).await;
        let got = gc.update_weight(date.and_then(at), lbs, tz).await.unwrap();
        assert_eq!(got, golden(scenario)["result"], "{scenario}");
        only_request(&server, scenario).await;
    }
}

#[tokio::test]
async fn update_weight_errors_are_wrapped_and_a_bad_zone_sends_nothing() {
    let (server, gc) = fake(ok_read(), ok_update()).await;
    let err = gc
        .update_weight(at("2025-12-10T04:05:06.789Z"), 150.0, "Mars/Base")
        .await
        .unwrap_err();
    assert_eq!(err.to_string(), golden("update_weight_bad_zone")["error"]);
    assert!(server.received_requests().await.unwrap().is_empty());

    let (_server, gc) = fake(ok_read(), boom()).await;
    let err = gc
        .update_weight(at("2025-12-10T04:05:06.789Z"), 150.0, "UTC")
        .await
        .unwrap_err();
    assert_eq!(err.to_string(), golden("update_weight_500")["error"]);
}
