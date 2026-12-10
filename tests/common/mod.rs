//! Shared test helpers. Every test talks to this fake server, never to real Garmin.
#![allow(dead_code)]

use chrono::{DateTime, FixedOffset, Utc};
use garmin_connect::clock::Clock;
use garmin_connect::token::{OAuth1Token, OAuth2Token};
use garmin_connect::{Credentials, GarminConnect};
use serde_json::{json, Value};
use std::sync::Arc;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Start a fake Garmin server on a random local port. Use `server.uri()` as the base URL.
pub async fn fake_garmin() -> MockServer {
    MockServer::start().await
}

/// A clock frozen at 2025-12-10T00:00:00Z in UTC.
pub struct Frozen;
impl Clock for Frozen {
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
        FixedOffset::east_opt(0).unwrap()
    }
}

/// A client with tokens that talks to `server`.
pub async fn client_for(server: &MockServer) -> GarminConnect {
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
    gc
}

/// A server that answers every request with `status` and `body`, and a client for it.
pub async fn served_status(status: u16, body: Value) -> (MockServer, GarminConnect) {
    let server = fake_garmin().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .mount(&server)
        .await;
    let gc = client_for(&server).await;
    (server, gc)
}

/// A server that answers every request with 200 and `body`.
pub async fn served(body: Value) -> (MockServer, GarminConnect) {
    served_status(200, body).await
}

/// A server that answers every request with 200 and an empty body.
pub async fn served_empty() -> (MockServer, GarminConnect) {
    let server = fake_garmin().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).insert_header("content-type", "application/json"))
        .mount(&server)
        .await;
    let gc = client_for(&server).await;
    (server, gc)
}

/// The last request the server saw, as (method, path, query).
pub async fn last_request(server: &MockServer) -> (String, String, Option<String>) {
    let reqs = server.received_requests().await.unwrap();
    let r = reqs.last().expect("no request was made");
    (
        r.method.to_string(),
        r.url.path().to_owned(),
        r.url.query().map(str::to_owned),
    )
}

/// A write the server saw: its verb, path, query, body (as sent) and the headers that matter.
#[derive(Debug)]
pub struct Written {
    pub method: String,
    pub path: String,
    pub query: Option<String>,
    pub body: String,
    pub content_type: Option<String>,
    pub method_override: Option<String>,
}

/// The last request the server saw, with its body.
pub async fn last_write(server: &MockServer) -> Written {
    let reqs = server.received_requests().await.unwrap();
    let r = reqs.last().expect("no request was made");
    let header = |name: &str| r.headers.get(name).map(|v| v.to_str().unwrap().to_owned());
    Written {
        method: r.method.to_string(),
        path: r.url.path().to_owned(),
        query: r.url.query().map(str::to_owned),
        body: String::from_utf8(r.body.clone()).unwrap(),
        content_type: header("content-type"),
        method_override: header("x-http-method-override"),
    }
}

/// Call a write and check the answer and the request it sent, body bytes included.
/// `wrote!(server, gc.x(..), "PUT", "/path", None, r#"{"a":1}"#)`; the body is `""` for none.
#[macro_export]
macro_rules! wrote {
    ($server:expr, $call:expr, $verb:expr, $path:expr, $query:expr, $body:expr) => {{
        let got = $call.await.unwrap_or_else(|e| panic!("{}: {e}", stringify!($call)));
        assert_eq!(got, serde_json::json!({"ok": 1}), "{}", stringify!($call));
        let w = $crate::common::last_write(&$server).await;
        assert_eq!(w.method, $verb, "{}", stringify!($call));
        assert_eq!(w.path, $path, "{}", stringify!($call));
        assert_eq!(w.query.as_deref(), $query, "{}", stringify!($call));
        assert_eq!(w.body, $body, "{}", stringify!($call));
        assert_eq!(w.method_override, None, "{}", stringify!($call));
    }};
}

/// `2025-12-09T12:00:00Z`, a date that is the 9th in every time zone the tests use.
pub fn day9() -> Option<DateTime<Utc>> {
    Some("2025-12-09T12:00:00Z".parse().unwrap())
}

/// Call a method and check the answer and the request it sent.
/// `check!(server, gc.get_x(args), "/path", Some("a=b"))`; the query is `None` for none.
#[macro_export]
macro_rules! check {
    ($server:expr, $call:expr, $path:expr, $query:expr) => {{
        let got = $call.await.unwrap_or_else(|e| panic!("{}: {e}", stringify!($call)));
        assert_eq!(got, serde_json::json!({"ok": 1}), "{}", stringify!($call));
        let (method, path, query) = $crate::common::last_request(&$server).await;
        assert_eq!(method, "GET", "{}", stringify!($call));
        assert_eq!(path, $path, "{}", stringify!($call));
        assert_eq!(query.as_deref(), $query, "{}", stringify!($call));
    }};
}
