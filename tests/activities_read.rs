//! The activity reads and user settings from `dist/garmin/GarminConnect.js:170-210`
//! (garmin-connect 1.6.2), checked against the golden captures.

mod common;

use chrono::FixedOffset;
use garmin_connect::clock::Clock;
use garmin_connect::{Credentials, GarminConnect};
use serde_json::{json, Value};
use std::sync::Arc;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Pins the clock at a millisecond with a fixed local offset, like the captures.
struct PinnedClock {
    ms: i64,
    offset: FixedOffset,
}

impl Clock for PinnedClock {
    fn nonce(&self) -> String {
        "nonceABCDEFGHIJKLMNOPQRSTUVWXYZ0".into()
    }
    fn timestamp(&self) -> u64 {
        1765324800
    }
    fn now_ms(&self) -> i64 {
        self.ms
    }
    fn offset_at(&self, _ms: i64) -> FixedOffset {
        self.offset
    }
}

fn golden(name: &str) -> Value {
    let p = format!("{}/tests/golden/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn offset_for(tz: &str) -> FixedOffset {
    match tz {
        "UTC" => FixedOffset::east_opt(0).unwrap(),
        "Asia/Makassar" => FixedOffset::east_opt(8 * 3600).unwrap(),
        other => panic!("unknown tz {other}"),
    }
}

/// The golden request's query string.
fn golden_query(g: &Value, i: usize) -> String {
    let url = g["requests"][i]["url"].as_str().unwrap();
    url.split_once('?')
        .map(|(_, q)| q.to_owned())
        .unwrap_or_default()
}

/// Login, plus the fake endpoints the four methods call, with the capture's answers.
async fn fake_with_reads(clock: Arc<dyn Clock>) -> (MockServer, GarminConnect) {
    let server = common::fake_garmin().await;
    Mock::given(path("/oauth_consumer.json"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"consumer_key": "CK", "consumer_secret": "CS"})),
        )
        .mount(&server)
        .await;
    let html = |b: &str| ResponseTemplate::new(200).set_body_raw(b.to_owned(), "text/html");
    Mock::given(path("/sso/embed"))
        .respond_with(html("<html>embed</html>"))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/sso/signin"))
        .respond_with(html(
            r#"<input type="hidden" name="_csrf" value="CSRF123" />"#,
        ))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/sso/signin"))
        .respond_with(html(r#"embed?ticket=ST-TICKET-1""#))
        .mount(&server)
        .await;
    Mock::given(path("/oauth-service/oauth/preauthorized"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_raw("oauth_token=OT1&oauth_token_secret=OS1", "text/plain"),
        )
        .mount(&server)
        .await;
    Mock::given(path("/oauth-service/oauth/exchange/user/2.0"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "scope": "x", "jti": "j", "access_token": "AT1", "token_type": "Bearer",
            "refresh_token": "RT1", "expires_in": 3600, "refresh_token_expires_in": 7200
        })))
        .mount(&server)
        .await;
    Mock::given(path("/userprofile-service/userprofile/user-settings/"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(golden("get_user_settings")["result"].clone()),
        )
        .mount(&server)
        .await;
    Mock::given(path("/activitylist-service/activities/search/activities"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(golden("get_activities")["result"].clone()),
        )
        .mount(&server)
        .await;
    Mock::given(path("/activity-service/activity/123"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(golden("get_activity")["result"].clone()),
        )
        .mount(&server)
        .await;
    Mock::given(path("/fitnessstats-service/activity"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(golden("count_activities")["result"].clone()),
        )
        .mount(&server)
        .await;
    let gc = GarminConnect::builder(Credentials::new(
        "test-user@example.com",
        "test-pass word&+",
    ))
    .base_urls(
        &server.uri(),
        &server.uri(),
        "https://connect.garmin.com/modern",
    )
    .oauth_consumer_url(&format!("{}/oauth_consumer.json", server.uri()))
    .clock(clock)
    .build()
    .unwrap();
    gc.login().await.unwrap();
    (server, gc)
}

async fn request_at(server: &MockServer, path: &str) -> wiremock::Request {
    server
        .received_requests()
        .await
        .unwrap()
        .into_iter()
        .find(|r| r.url.path() == path)
        .unwrap_or_else(|| panic!("no request to {path}"))
}

#[tokio::test]
async fn get_user_settings_matches_the_original() {
    let g = golden("get_user_settings");
    let (server, gc) = fake_with_reads(Arc::new(PinnedClock {
        ms: 1765324800000,
        offset: offset_for("UTC"),
    }))
    .await;
    assert_eq!(gc.get_user_settings().await.unwrap(), g["result"]);
    let req = request_at(&server, "/userprofile-service/userprofile/user-settings/").await;
    assert_eq!(req.url.path(), g["requests"][0]["path"]);
    assert_eq!(req.url.query(), None);
    assert_eq!(req.headers.get("authorization").unwrap(), "Bearer AT1");
}

#[tokio::test]
async fn get_activities_matches_the_original() {
    let g = golden("get_activities");
    let (server, gc) = fake_with_reads(Arc::new(PinnedClock {
        ms: 1765324800000,
        offset: offset_for("UTC"),
    }))
    .await;
    let result = gc
        .get_activities(Some(0), Some(20), None, None)
        .await
        .unwrap();
    assert_eq!(result, g["result"]);
    let req = request_at(
        &server,
        "/activitylist-service/activities/search/activities",
    )
    .await;
    assert_eq!(req.url.path(), g["requests"][0]["path"]);
    assert_eq!(req.url.query().unwrap_or_default(), golden_query(&g, 0));
}

#[tokio::test]
async fn get_activities_with_types_matches_the_original() {
    let g = golden("get_activities_with_types");
    let (server, gc) = fake_with_reads(Arc::new(PinnedClock {
        ms: 1765324800000,
        offset: offset_for("UTC"),
    }))
    .await;
    let result = gc
        .get_activities(Some(10), Some(5), Some("running"), Some("trail_running"))
        .await
        .unwrap();
    assert_eq!(result, g["result"]);
    let req = request_at(
        &server,
        "/activitylist-service/activities/search/activities",
    )
    .await;
    assert_eq!(req.url.query().unwrap_or_default(), golden_query(&g, 0));
}

#[tokio::test]
async fn get_activity_matches_the_original() {
    let g = golden("get_activity");
    let (server, gc) = fake_with_reads(Arc::new(PinnedClock {
        ms: 1765324800000,
        offset: offset_for("UTC"),
    }))
    .await;
    assert_eq!(gc.get_activity(123).await.unwrap(), g["result"]);
    let req = request_at(&server, "/activity-service/activity/123").await;
    assert_eq!(req.url.path(), g["requests"][0]["path"]);
    assert_eq!(req.url.query(), None);
}

#[tokio::test]
async fn get_activity_zero_has_the_original_error_and_sends_nothing() {
    let g = golden("get_activity_missing");
    let (server, gc) = fake_with_reads(Arc::new(PinnedClock {
        ms: 1765324800000,
        offset: offset_for("UTC"),
    }))
    .await;
    let err = gc.get_activity(0).await.unwrap_err();
    assert_eq!(err.to_string(), g["error"]);
    let reads = server
        .received_requests()
        .await
        .unwrap()
        .into_iter()
        .filter(|r| r.url.path().starts_with("/activity-service"))
        .count();
    assert_eq!(reads, 0, "no request may be sent for a missing id");
}

#[tokio::test]
async fn count_activities_matches_the_original() {
    let g = golden("count_activities");
    let (server, gc) = fake_with_reads(Arc::new(PinnedClock {
        ms: 1765324800000,
        offset: offset_for("UTC"),
    }))
    .await;
    assert_eq!(gc.count_activities().await.unwrap(), g["result"]);
    let req = request_at(&server, "/fitnessstats-service/activity").await;
    assert_eq!(req.url.path(), g["requests"][0]["path"]);
    assert_eq!(req.url.query().unwrap_or_default(), golden_query(&g, 0));
}

#[tokio::test]
async fn count_activities_end_date_follows_the_local_time_zone() {
    for run in golden("count_end_date")["runs"].as_array().unwrap() {
        let (server, gc) = fake_with_reads(Arc::new(PinnedClock {
            ms: run["now_ms"].as_i64().unwrap(),
            offset: offset_for(run["tz"].as_str().unwrap()),
        }))
        .await;
        gc.count_activities().await.unwrap();
        let req = request_at(&server, "/fitnessstats-service/activity").await;
        let end_date = req
            .url
            .query()
            .unwrap_or_default()
            .split('&')
            .find_map(|p| p.strip_prefix("endDate="))
            .unwrap_or_else(|| panic!("no endDate in {}", req.url.query().unwrap_or_default()));
        assert_eq!(end_date, run["end_date"], "tz {}", run["tz"]);
    }
}
