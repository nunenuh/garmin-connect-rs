//! `getSleepData` and `getSleepDuration` from `dist/garmin/GarminConnect.js:398-445`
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

/// A client with tokens, and one answer for every sleep request.
async fn fake(sleep: ResponseTemplate) -> (MockServer, GarminConnect) {
    let server = common::fake_garmin().await;
    Mock::given(path_regex("^/sleep-service/sleep/dailySleepData$"))
        .respond_with(sleep)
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

fn ok() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({"dailySleepDTO": {"calendarDate": "2025-12-10",
        "sleepStartTimestampGMT": 1765299000000_i64, "sleepEndTimestampGMT": 1765326300000_i64, "sleepTimeSeconds": 27300}}))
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

async fn only_url(server: &MockServer) -> (String, Option<String>) {
    let reqs = server.received_requests().await.unwrap();
    assert_eq!(reqs.len(), 1);
    (
        reqs[0].url.path().to_owned(),
        reqs[0].url.query().map(str::to_owned),
    )
}

fn golden_path_query(g: &Value) -> (String, Option<String>) {
    let url = g["requests"][0]["url"].as_str().unwrap();
    let rest = url.split_once(".com").unwrap().1;
    match rest.split_once('?') {
        Some((p, q)) => (p.to_owned(), Some(q.to_owned())),
        None => (rest.to_owned(), None),
    }
}

#[tokio::test]
async fn sleep_data_sends_the_date_and_returns_the_answer() {
    let (server, gc) = fake(ok()).await;
    let g = golden("get_sleep_data");
    assert_eq!(gc.get_sleep_data(None).await.unwrap(), g["result"]);
    assert_eq!(only_url(&server).await, golden_path_query(&g));
}

#[tokio::test]
async fn sleep_data_for_a_given_date() {
    let (server, gc) = fake(ok()).await;
    let g = golden("get_sleep_data_given_date");
    gc.get_sleep_data(at("2025-12-09T23:30:00Z")).await.unwrap();
    assert_eq!(only_url(&server).await, golden_path_query(&g));
}

#[tokio::test]
async fn sleep_data_empty_answer_is_an_error() {
    let (_server, gc) = fake(empty()).await;
    let err = gc.get_sleep_data(None).await.unwrap_err();
    assert_eq!(err.to_string(), golden("get_sleep_data_empty")["error"]);
}

#[tokio::test]
async fn sleep_data_errors_are_wrapped() {
    let (_server, gc) = fake(boom()).await;
    let err = gc.get_sleep_data(None).await.unwrap_err();
    assert_eq!(err.to_string(), golden("get_sleep_data_500")["error"]);
}

#[tokio::test]
async fn sleep_duration_is_hours_and_minutes() {
    let (server, gc) = fake(ok()).await;
    let g = golden("get_sleep_duration");
    assert_eq!(gc.get_sleep_duration(None).await.unwrap(), g["result"]);
    assert_eq!(only_url(&server).await, golden_path_query(&g));
}

#[tokio::test]
async fn sleep_duration_for_a_given_date() {
    let (server, gc) = fake(ok()).await;
    let g = golden("get_sleep_duration_given_date");
    assert_eq!(
        gc.get_sleep_duration(at("2025-12-09T23:30:00Z"))
            .await
            .unwrap(),
        g["result"]
    );
    assert_eq!(only_url(&server).await, golden_path_query(&g));
}

#[tokio::test]
async fn sleep_duration_without_the_sleep_object_or_an_end_is_an_error() {
    let (_server, gc) = fake(json_ok(json!({"other": 1}))).await;
    let err = gc.get_sleep_duration(None).await.unwrap_err();
    assert_eq!(
        err.to_string(),
        golden("get_sleep_duration_no_dto")["error"]
    );

    let (_server, gc) = fake(json_ok(
        json!({"dailySleepDTO": {"sleepStartTimestampGMT": 1765299000000_i64}}),
    ))
    .await;
    let err = gc.get_sleep_duration(None).await.unwrap_err();
    assert_eq!(
        err.to_string(),
        golden("get_sleep_duration_missing_end")["error"]
    );
}

/// `null` is not `undefined`, so the original lets it through and counts it as 0.
#[tokio::test]
async fn sleep_duration_counts_a_null_start_as_zero() {
    let (_server, gc) = fake(json_ok(
        json!({"dailySleepDTO": {"sleepStartTimestampGMT": null, "sleepEndTimestampGMT": 5400000}}),
    ))
    .await;
    assert_eq!(
        gc.get_sleep_duration(None).await.unwrap(),
        golden("get_sleep_duration_null_start")["result"]
    );
}

#[tokio::test]
async fn sleep_duration_errors_are_wrapped_twice() {
    let (_server, gc) = fake(empty()).await;
    let err = gc.get_sleep_duration(None).await.unwrap_err();
    assert_eq!(err.to_string(), golden("get_sleep_duration_empty")["error"]);

    let (_server, gc) = fake(boom()).await;
    let err = gc.get_sleep_duration(None).await.unwrap_err();
    assert_eq!(err.to_string(), golden("get_sleep_duration_500")["error"]);
}

/// JavaScript's `!sleepData`: `0`, `null` and `""` are as empty as no body at all.
#[tokio::test]
async fn sleep_data_falsy_answers_are_empty() {
    for body in [json!(0), json!(null), json!("")] {
        let (_server, gc) = fake(json_ok(body)).await;
        let err = gc.get_sleep_data(None).await.unwrap_err();
        assert_eq!(err.to_string(), golden("get_sleep_data_empty")["error"]);
    }
}

/// A string timestamp is a number to the subtraction: blank is 0, text is `NaN` (`null`).
#[tokio::test]
async fn sleep_duration_coerces_string_timestamps_like_javascript() {
    for (start, scenario) in [
        (" ", "get_sleep_duration_blank_start"),
        ("abc", "get_sleep_duration_text_start"),
    ] {
        let (_server, gc) = fake(json_ok(
            json!({"dailySleepDTO": {"sleepStartTimestampGMT": start, "sleepEndTimestampGMT": 5400000}}),
        ))
        .await;
        assert_eq!(
            gc.get_sleep_duration(None).await.unwrap(),
            golden(scenario)["result"],
            "{scenario}"
        );
    }
}
