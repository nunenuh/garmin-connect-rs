//! Garmin's rate limits (extension). A 429 (or 427) on an API request is retried a bounded
//! number of times with a backoff that honours `Retry-After`; then it is `Error::RateLimited`.
//! The sign-in, the code check and the token refresh are never retried. Fake server only.

mod common;

use garmin_connect::{Credentials, Error, GarminConnect};
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

/// Answers the first `n` requests with `limited` and every later one with 200.
struct Limited {
    n: usize,
    seen: AtomicUsize,
    limited: ResponseTemplate,
}

impl Respond for Limited {
    fn respond(&self, _: &Request) -> ResponseTemplate {
        if self.seen.fetch_add(1, Ordering::SeqCst) < self.n {
            self.limited.clone()
        } else {
            ResponseTemplate::new(200).set_body_json(json!({"ok": 1}))
        }
    }
}

async fn serve(n: usize, limited: ResponseTemplate) -> MockServer {
    let server = common::fake_garmin().await;
    Mock::given(path("/x"))
        .respond_with(Limited {
            n,
            seen: AtomicUsize::new(0),
            limited,
        })
        .mount(&server)
        .await;
    server
}

fn builder(server: &MockServer) -> garmin_connect::Builder {
    GarminConnect::builder(Credentials::new("u", "p"))
        .base_urls(
            &server.uri(),
            &server.uri(),
            "https://connect.garmin.com/modern",
        )
        .oauth_consumer_url(&format!("{}/oauth_consumer.json", server.uri()))
        .clock(Arc::new(common::Frozen))
        .rate_limit_backoff(Duration::from_millis(20))
}

async fn loaded(b: garmin_connect::Builder) -> GarminConnect {
    let gc = b.build().unwrap();
    use garmin_connect::token::{OAuth1Token, OAuth2Token};
    let o1 = json!({"oauth_token": "OT1", "oauth_token_secret": "OS1"});
    let o2 = json!({"access_token": "AT1", "refresh_token": "RT1", "expires_in": 3600});
    gc.load_token(
        OAuth1Token::from_map(o1.as_object().unwrap().clone()),
        OAuth2Token::from_map(o2.as_object().unwrap().clone()),
    )
    .await;
    gc
}

fn url(server: &MockServer) -> String {
    format!("{}/x", server.uri())
}

async fn count(server: &MockServer) -> usize {
    server.received_requests().await.unwrap().len()
}

#[tokio::test]
async fn a_429_is_retried_with_a_growing_wait_until_it_passes() {
    let server = serve(2, ResponseTemplate::new(429)).await;
    let gc = loaded(builder(&server)).await;
    let t = Instant::now();
    assert_eq!(gc.get(&url(&server)).await.unwrap(), json!({"ok": 1}));
    assert_eq!(count(&server).await, 3);
    // 20 ms, then 40 ms
    assert!(
        t.elapsed() >= Duration::from_millis(60),
        "{:?}",
        t.elapsed()
    );
}

#[tokio::test]
async fn a_427_is_the_same_as_a_429() {
    let server = serve(1, ResponseTemplate::new(427)).await;
    let gc = loaded(builder(&server)).await;
    assert_eq!(gc.get(&url(&server)).await.unwrap(), json!({"ok": 1}));
    assert_eq!(count(&server).await, 2);
}

#[tokio::test]
async fn after_the_retries_it_is_rate_limited_with_the_status() {
    let server = serve(usize::MAX, ResponseTemplate::new(429)).await;
    let gc = loaded(builder(&server)).await;
    let err = gc.get(&url(&server)).await.unwrap_err();
    assert!(
        matches!(
            err,
            Error::RateLimited {
                status: 429,
                retry_after_secs: None
            }
        ),
        "{err}"
    );
    assert_eq!(count(&server).await, 4, "one try and three retries");
    assert!(
        err.to_string()
            .starts_with("Garmin is rate limiting this client (HTTP 429)"),
        "{err}"
    );
}

#[tokio::test]
async fn the_number_of_retries_can_be_set_and_turned_off() {
    let server = serve(usize::MAX, ResponseTemplate::new(429)).await;
    let gc = loaded(builder(&server).rate_limit_retries(1)).await;
    gc.get(&url(&server)).await.unwrap_err();
    assert_eq!(count(&server).await, 2);

    let server = serve(usize::MAX, ResponseTemplate::new(429)).await;
    let gc = loaded(builder(&server).rate_limit_retries(0)).await;
    let err = gc.get(&url(&server)).await.unwrap_err();
    assert!(matches!(err, Error::RateLimited { .. }));
    assert_eq!(count(&server).await, 1);
}

#[tokio::test]
async fn retry_after_is_honoured_and_a_long_one_is_not_waited_for() {
    // 0 seconds: retried at once, even though the backoff alone would wait 10 s
    let limited = ResponseTemplate::new(429).insert_header("retry-after", "0");
    let server = serve(1, limited).await;
    let gc = loaded(builder(&server).rate_limit_backoff(Duration::from_secs(10))).await;
    let t = Instant::now();
    gc.get(&url(&server)).await.unwrap();
    assert!(t.elapsed() < Duration::from_secs(5));

    // ten minutes: more than a call should block for; it is reported, not slept through
    let limited = ResponseTemplate::new(429).insert_header("retry-after", "600");
    let server = serve(usize::MAX, limited).await;
    let gc = loaded(builder(&server)).await;
    let err = tokio::time::timeout(Duration::from_secs(5), gc.get(&url(&server)))
        .await
        .expect("a ten-minute Retry-After must not be slept through")
        .unwrap_err();
    assert!(
        matches!(
            err,
            Error::RateLimited {
                status: 429,
                retry_after_secs: Some(600)
            }
        ),
        "{err}"
    );
    assert!(err.to_string().contains("retry after 600 s"), "{err}");
    assert_eq!(count(&server).await, 1);
}

#[tokio::test]
async fn a_retry_sends_the_same_request_again() {
    let server = common::fake_garmin().await;
    Mock::given(method("POST"))
        .and(path("/x"))
        .respond_with(Limited {
            n: 1,
            seen: AtomicUsize::new(0),
            limited: ResponseTemplate::new(429),
        })
        .mount(&server)
        .await;
    let gc = loaded(builder(&server)).await;
    gc.post(&url(&server), Some(&json!({"a": [1, 2]})))
        .await
        .unwrap();
    let reqs = server.received_requests().await.unwrap();
    assert_eq!(reqs.len(), 2);
    assert_eq!(reqs[0].body, reqs[1].body);
    assert_eq!(reqs[1].body, br#"{"a":[1,2]}"#);
    assert_eq!(
        reqs[0].headers.get("authorization"),
        reqs[1].headers.get("authorization")
    );
}

#[tokio::test]
async fn a_download_is_rate_limited_too() {
    let server = serve(usize::MAX, ResponseTemplate::new(429)).await;
    let gc = loaded(builder(&server).rate_limit_retries(1)).await;
    let err = gc.get_bytes(&url(&server)).await.unwrap_err();
    assert!(matches!(err, Error::RateLimited { .. }), "{err}");
}

#[tokio::test]
async fn a_429_after_a_refresh_is_retried_too() {
    let server = common::fake_garmin().await;
    Mock::given(method("GET"))
        .and(path("/oauth_consumer.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "consumer_key": "CK", "consumer_secret": "CS"
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/oauth-service/oauth/exchange/user/2.0"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "AT2", "refresh_token": "RT2",
            "expires_in": 3600, "refresh_token_expires_in": 7200
        })))
        .mount(&server)
        .await;
    // 401 with the old token, then 429, then 200
    Mock::given(path("/x"))
        .and(wiremock::matchers::header("authorization", "Bearer AT1"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({})))
        .mount(&server)
        .await;
    Mock::given(path("/x"))
        .and(wiremock::matchers::header("authorization", "Bearer AT2"))
        .respond_with(Limited {
            n: 1,
            seen: AtomicUsize::new(0),
            limited: ResponseTemplate::new(429),
        })
        .mount(&server)
        .await;
    let gc = loaded(builder(&server)).await;
    assert_eq!(gc.get(&url(&server)).await.unwrap(), json!({"ok": 1}));
}

#[tokio::test]
async fn the_sign_in_is_never_retried() {
    let server = common::fake_garmin().await;
    Mock::given(method("GET"))
        .and(path("/oauth_consumer.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "consumer_key": "CK", "consumer_secret": "CS"
        })))
        .mount(&server)
        .await;
    Mock::given(path("/sso/embed"))
        .respond_with(ResponseTemplate::new(429).set_body_raw("slow down", "text/plain"))
        .mount(&server)
        .await;
    let gc = builder(&server).build().unwrap();
    let err = gc.login().await.unwrap_err();
    assert!(err.to_string().starts_with("ERROR: (429)"), "{err}");
    let reqs = server.received_requests().await.unwrap();
    assert_eq!(
        reqs.iter().filter(|r| r.url.path() == "/sso/embed").count(),
        1
    );
}
