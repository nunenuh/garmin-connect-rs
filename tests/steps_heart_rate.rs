//! `getSteps` and `getHeartRate` from `dist/garmin/GarminConnect.js:375-460`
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

/// A client with tokens, and one answer for every steps / heart-rate request.
async fn fake(steps: ResponseTemplate, heart: ResponseTemplate) -> (MockServer, GarminConnect) {
    let server = common::fake_garmin().await;
    Mock::given(path_regex("^/usersummary-service/stats/steps/daily/"))
        .respond_with(steps)
        .mount(&server)
        .await;
    Mock::given(path_regex("^/wellness-service/wellness/dailyHeartRate$"))
        .respond_with(heart)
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

fn ok(scenario: &str) -> ResponseTemplate {
    // The capture's answers, which are the same for every scenario that succeeds.
    let body = match scenario {
        "steps" => {
            json!([{"calendarDate": "2025-12-10", "totalSteps": 8123}, {"calendarDate": "2025-12-09", "totalSteps": 1}])
        }
        _ => json!({"calendarDate": "2025-12-10", "restingHeartRate": 48, "maxHeartRate": 171}),
    };
    ResponseTemplate::new(200).set_body_json(body)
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
async fn steps_use_today_when_no_date_is_given() {
    let (server, gc) = fake(ok("steps"), ok("heart")).await;
    let g = golden("get_steps");
    assert_eq!(gc.get_steps(None).await.unwrap(), g["result"]);
    assert_eq!(only_url(&server).await, golden_path_query(&g));
}

#[tokio::test]
async fn steps_for_a_given_date_ask_for_that_day() {
    let (server, gc) = fake(ok("steps"), ok("heart")).await;
    let g = golden("get_steps_given_date");
    assert_eq!(
        gc.get_steps(at("2025-12-09T12:00:00Z")).await.unwrap(),
        g["result"]
    );
    assert_eq!(only_url(&server).await, golden_path_query(&g));
}

#[tokio::test]
async fn steps_for_an_unknown_day_have_the_original_text() {
    let (_server, gc) = fake(ok("steps"), ok("heart")).await;
    let err = gc.get_steps(at("2025-12-08T12:00:00Z")).await.unwrap_err();
    assert_eq!(err.to_string(), golden("get_steps_not_found")["error"]);
}

#[tokio::test]
async fn steps_answered_with_a_non_list_fail_like_the_original_type_error() {
    let (_server, gc) = fake(
        ResponseTemplate::new(200).set_body_json(json!({"not": "a list"})),
        ok("heart"),
    )
    .await;
    let err = gc.get_steps(None).await.unwrap_err();
    assert_eq!(err.to_string(), golden("get_steps_not_array")["error"]);
}

#[tokio::test]
async fn steps_errors_are_not_wrapped() {
    let (_server, gc) = fake(boom(), ok("heart")).await;
    let err = gc.get_steps(None).await.unwrap_err();
    assert_eq!(err.to_string(), golden("get_steps_500")["error"]);
}

#[tokio::test]
async fn heart_rate_sends_the_date_as_a_param() {
    let (server, gc) = fake(ok("steps"), ok("heart")).await;
    let g = golden("get_heart_rate");
    assert_eq!(gc.get_heart_rate(None).await.unwrap(), g["result"]);
    assert_eq!(only_url(&server).await, golden_path_query(&g));
}

/// 23:30 UTC on the 9th is still the 9th in the capture's UTC process.
#[tokio::test]
async fn heart_rate_for_a_given_date() {
    let (server, gc) = fake(ok("steps"), ok("heart")).await;
    let g = golden("get_heart_rate_given_date");
    gc.get_heart_rate(at("2025-12-09T23:30:00Z")).await.unwrap();
    assert_eq!(only_url(&server).await, golden_path_query(&g));
}

#[tokio::test]
async fn heart_rate_errors_are_wrapped() {
    let (_server, gc) = fake(ok("steps"), boom()).await;
    let err = gc.get_heart_rate(None).await.unwrap_err();
    assert_eq!(err.to_string(), golden("get_heart_rate_500")["error"]);
}
