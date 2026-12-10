//! `getGolfSummary` and `getGolfScorecard` from `dist/garmin/GarminConnect.js:579-625`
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

/// A client with tokens, and one answer for the summary and one for the detail.
async fn fake(summary: ResponseTemplate, detail: ResponseTemplate) -> (MockServer, GarminConnect) {
    let server = common::fake_garmin().await;
    Mock::given(path_regex("^/gcs-golfcommunity/api/v2/scorecard/summary$"))
        .respond_with(summary)
        .mount(&server)
        .await;
    Mock::given(path_regex("^/gcs-golfcommunity/api/v2/scorecard/detail$"))
        .respond_with(detail)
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

fn summary_ok() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({"scorecardSummaries": [{"id": 123456789012_i64, "courseName": "Test GC", "strokes": 82}]}))
}

fn detail_ok() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({"scorecardDetails": [{"scorecard": {"id": 123456789012_i64, "holes": [{"number": 1, "strokes": 5}]}}]}))
}

fn empty() -> ResponseTemplate {
    ResponseTemplate::new(200)
        .insert_header("content-type", "application/json")
        .set_body_string("")
}

fn boom() -> ResponseTemplate {
    ResponseTemplate::new(500).set_body_json(json!({"error": "boom"}))
}

/// The one request, as (path, query), against the capture's.
async fn request_matches(server: &MockServer, scenario: &str) {
    let g = golden(scenario);
    let got = server.received_requests().await.unwrap();
    assert_eq!(got.len(), 1, "{scenario}");
    let url = g["requests"][0]["url"].as_str().unwrap();
    let rest = url.split_once(".com").unwrap().1;
    let (path, query) = rest
        .split_once('?')
        .map_or((rest, None), |(p, q)| (p, Some(q)));
    assert_eq!(got[0].method.as_str(), "GET", "{scenario}");
    assert_eq!(got[0].url.path(), path, "{scenario}");
    assert_eq!(got[0].url.query(), query, "{scenario}");
}

#[tokio::test]
async fn golf_summary_matches_the_capture() {
    let (server, gc) = fake(summary_ok(), detail_ok()).await;
    assert_eq!(
        gc.get_golf_summary().await.unwrap(),
        golden("get_golf_summary")["result"]
    );
    request_matches(&server, "get_golf_summary").await;
}

#[tokio::test]
async fn golf_scorecard_sends_the_id_as_scorecard_ids() {
    let (server, gc) = fake(summary_ok(), detail_ok()).await;
    assert_eq!(
        gc.get_golf_scorecard(123456789012).await.unwrap(),
        golden("get_golf_scorecard")["result"]
    );
    request_matches(&server, "get_golf_scorecard").await;
}

#[tokio::test]
async fn golf_errors_are_wrapped_with_their_own_names() {
    for (summary, scenario) in [
        (empty(), "get_golf_summary_empty"),
        (boom(), "get_golf_summary_500"),
    ] {
        let (_, gc) = fake(summary, detail_ok()).await;
        let err = gc.get_golf_summary().await.unwrap_err();
        assert_eq!(err.to_string(), golden(scenario)["error"], "{scenario}");
    }
    for (detail, scenario) in [
        (empty(), "get_golf_scorecard_empty"),
        (boom(), "get_golf_scorecard_500"),
    ] {
        let (_, gc) = fake(summary_ok(), detail).await;
        let err = gc.get_golf_scorecard(123456789012).await.unwrap_err();
        assert_eq!(err.to_string(), golden(scenario)["error"], "{scenario}");
    }
}
