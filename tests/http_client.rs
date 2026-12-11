//! Authenticated requests with refresh-on-401, ported from the axios interceptors and
//! get/post/put/delete in `dist/common/HttpClient.js` (garmin-connect 1.6.2), WITHOUT the
//! original's stuck module-global `isRefreshing` flag.

mod common;

use chrono::FixedOffset;
use garmin_connect::clock::Clock;
use garmin_connect::http::{self, HttpClient};
use garmin_connect::oauth1::{self, KeySecret};
use garmin_connect::token::{OAuth1Token, OAuth2Token};
use garmin_connect::Urls;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

struct FixedClock;
impl Clock for FixedClock {
    fn nonce(&self) -> String {
        "nonceABCDEFGHIJKLMNOPQRSTUVWXYZ0".into()
    }
    fn timestamp(&self) -> u64 {
        1765324800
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

fn tokens(access: &str) -> (OAuth1Token, OAuth2Token) {
    let o1 = json!({"oauth_token": "OT1", "oauth_token_secret": "OS1"});
    let o2 = json!({"access_token": access, "refresh_token": "RT1", "expires_in": 3600});
    (
        OAuth1Token::from_map(o1.as_object().unwrap().clone()),
        OAuth2Token::from_map(o2.as_object().unwrap().clone()),
    )
}

fn exchange_ok(access: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "scope": "x", "jti": "j", "access_token": access, "token_type": "Bearer",
        "refresh_token": "RT1", "expires_in": 3600, "refresh_token_expires_in": 7200
    }))
}

struct Setup {
    server: MockServer,
    client: Arc<HttpClient>,
}

impl Setup {
    async fn new(timeout: Duration, refresh_deadline: Duration) -> Self {
        let server = common::fake_garmin().await;
        Mock::given(method("GET"))
            .and(path("/oauth_consumer.json"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"consumer_key": "CK", "consumer_secret": "CS"})),
            )
            .mount(&server)
            .await;
        let urls = Urls::with_bases(
            &server.uri(),
            &server.uri(),
            "https://connect.garmin.com/modern",
        )
        .with_oauth_consumer_url(&format!("{}/oauth_consumer.json", server.uri()));
        let client = HttpClient::new(
            http::client(timeout).unwrap(),
            urls,
            Arc::new(FixedClock),
            refresh_deadline,
        );
        Self {
            server,
            client: Arc::new(client),
        }
    }

    async fn default() -> Self {
        Self::new(Duration::from_secs(5), Duration::from_secs(5)).await
    }

    fn url(&self, p: &str) -> String {
        format!("{}{p}", self.server.uri())
    }

    async fn requests(&self, p: &str) -> Vec<wiremock::Request> {
        self.server
            .received_requests()
            .await
            .unwrap()
            .into_iter()
            .filter(|r| r.url.path() == p)
            .collect()
    }

    /// 200 for `Bearer <ok>`, 401 for anything else.
    async fn resource(&self, ok: &str) {
        Mock::given(path("/test/resource"))
            .and(header("authorization", format!("Bearer {ok}").as_str()))
            .respond_with(|r: &wiremock::Request| {
                ResponseTemplate::new(200)
                    .set_body_json(json!({"ok": true, "method": r.method.as_str()}))
            })
            .with_priority(1)
            .mount(&self.server)
            .await;
        Mock::given(path("/test/resource"))
            .respond_with(ResponseTemplate::new(401).set_body_json(json!({"error": "expired"})))
            .with_priority(5)
            .mount(&self.server)
            .await;
    }
}

fn hdr(r: &wiremock::Request, k: &str) -> Option<String> {
    r.headers.get(k).map(|v| v.to_str().unwrap().to_string())
}

/// Headers of a golden request, minus transport-only ones.
fn golden_headers(g: &Value, i: usize) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = g["requests"][i]["headers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| {
            (
                h[0].as_str().unwrap().to_ascii_lowercase(),
                h[1].as_str().unwrap().to_string(),
            )
        })
        .filter(|(k, _)| {
            !["host", "connection", "accept-encoding", "content-length"].contains(&k.as_str())
        })
        .collect();
    v.sort();
    v
}

fn got_headers(r: &wiremock::Request) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = r
        .headers
        .iter()
        .map(|(k, v)| (k.as_str().to_string(), v.to_str().unwrap().to_string()))
        .filter(|(k, _)| {
            !["host", "connection", "accept-encoding", "content-length"].contains(&k.as_str())
        })
        .collect();
    v.sort();
    v
}

#[tokio::test]
async fn get_post_put_delete_send_what_the_original_sent() {
    let s = Setup::default().await;
    s.resource("AT1").await;
    let (o1, o2) = tokens("AT1");
    s.client.load_tokens(o1, o2).await;

    let got = s
        .client
        .get(&s.url("/test/resource?b=2&a=1"))
        .await
        .unwrap();
    assert_eq!(got, golden("get_ok")["result"]);
    s.client
        .post(
            &s.url("/test/resource"),
            Some(&json!({"rpe": 7, "note": "hi"})),
        )
        .await
        .unwrap();
    s.client
        .put(&s.url("/test/resource"), Some(&json!({"name": "Run"})))
        .await
        .unwrap();
    let del = s.client.delete(&s.url("/test/resource")).await.unwrap();
    assert_eq!(del, golden("delete_ok")["result"]);

    let reqs = s.requests("/test/resource").await;
    for (r, name) in reqs
        .iter()
        .zip(["get_ok", "post_ok", "put_ok", "delete_ok"])
    {
        let g = golden(name);
        assert_eq!(r.method.as_str(), g["requests"][0]["method"], "{name}");
        assert_eq!(got_headers(r), golden_headers(&g, 0), "{name} headers");
        assert_eq!(
            String::from_utf8_lossy(&r.body),
            g["requests"][0]["body_utf8"].as_str().unwrap(),
            "{name} body"
        );
    }
    assert_eq!(reqs[0].url.query(), Some("b=2&a=1"));
    assert_eq!(hdr(&reqs[3], "content-length").as_deref(), Some("0"));
}

#[tokio::test]
async fn a_500_has_the_original_error_text() {
    let s = Setup::default().await;
    Mock::given(path("/test/fail"))
        .respond_with(ResponseTemplate::new(500).set_body_json(json!({"error": "boom"})))
        .mount(&s.server)
        .await;
    let (o1, o2) = tokens("AT1");
    s.client.load_tokens(o1, o2).await;
    let err = s.client.get(&s.url("/test/fail")).await.unwrap_err();
    assert_eq!(
        err.to_string(),
        golden("get_500")["error"].as_str().unwrap()
    );
}

#[tokio::test]
async fn a_401_refreshes_once_and_retries_like_the_original() {
    let s = Setup::default().await;
    s.resource("AT2").await;
    Mock::given(method("POST"))
        .and(path("/oauth-service/oauth/exchange/user/2.0"))
        .respond_with(exchange_ok("AT2"))
        .mount(&s.server)
        .await;
    let (o1, o2) = tokens("AT_EXPIRED");
    s.client.load_tokens(o1, o2).await;

    let got = s.client.get(&s.url("/test/resource")).await.unwrap();
    let g = golden("get_401_then_refresh");
    assert_eq!(got, g["result"]["response"]);

    // same sequence as the capture: request, consumer (was missing), exchange, retry
    let all = s.server.received_requests().await.unwrap();
    let seq: Vec<(String, String, Option<String>)> = all
        .iter()
        .map(|r| {
            (
                r.method.to_string(),
                r.url.path().to_string(),
                hdr(r, "authorization"),
            )
        })
        .collect();
    let want: Vec<(String, String, Option<String>)> = g["requests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let auth = r["headers"]
                .as_array()
                .unwrap()
                .iter()
                .find(|h| h[0] == "Authorization")
                .map(|h| h[1].as_str().unwrap().to_string());
            (
                r["method"].as_str().unwrap().into(),
                r["path"].as_str().unwrap().into(),
                auth,
            )
        })
        .collect();
    assert_eq!(seq, want);

    // the exchange is signed with the stored OAuth1 token, no Bearer
    let ex = &all[2];
    let q: Vec<(String, String)> = ex
        .url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    assert!(q.contains(&("oauth_token".into(), "OT1".into())));
    let expect = oauth1::sign(
        "POST",
        &s.url("/oauth-service/oauth/exchange/user/2.0"),
        &[],
        &KeySecret::new("CK", "CS"),
        Some(&KeySecret::new("OT1", "OS1")),
        "nonceABCDEFGHIJKLMNOPQRSTUVWXYZ0",
        1765324800,
    )
    .unwrap();
    assert_eq!(ex.url.query(), Some(expect.to_query().as_str()));

    let t = s.client.tokens().await;
    assert_eq!(
        serde_json::to_string(t.oauth2.as_ref().unwrap()).unwrap(),
        serde_json::to_string(&g["result"]["tokens_after"]["oauth2"]).unwrap()
    );
}

#[tokio::test]
async fn a_second_401_after_refresh_is_an_error_like_the_original() {
    let s = Setup::default().await;
    s.resource("NEVER").await;
    Mock::given(method("POST"))
        .and(path("/oauth-service/oauth/exchange/user/2.0"))
        .respond_with(exchange_ok("AT2"))
        .mount(&s.server)
        .await;
    let (o1, o2) = tokens("AT_EXPIRED");
    s.client.load_tokens(o1, o2).await;
    let err = s
        .client
        .get(&s.url("/test/resource"))
        .await
        .unwrap_err()
        .to_string();
    assert_eq!(err, r#"ERROR: (401), Unauthorized, {"error":"expired"}"#);
    // the capture's text differs only in the body the fake server sent
    let g = golden("get_401_after_refresh");
    assert!(g["error"]
        .as_str()
        .unwrap()
        .starts_with("ERROR: (401), Unauthorized, "));
    assert_eq!(
        s.requests("/test/resource").await.len(),
        2,
        "one retry only"
    );
}

#[tokio::test]
async fn failed_refresh_gives_the_original_error_then_the_next_call_recovers() {
    let s = Setup::default().await;
    s.resource("AT2").await;
    Mock::given(method("POST"))
        .and(path("/oauth-service/oauth/exchange/user/2.0"))
        .respond_with(ResponseTemplate::new(500).set_body_json(json!({"error": "exchange down"})))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&s.server)
        .await;
    Mock::given(method("POST"))
        .and(path("/oauth-service/oauth/exchange/user/2.0"))
        .respond_with(exchange_ok("AT2"))
        .with_priority(5)
        .mount(&s.server)
        .await;
    let (o1, o2) = tokens("AT_EXPIRED");
    s.client.load_tokens(o1, o2).await;

    let first = s
        .client
        .get(&s.url("/test/resource"))
        .await
        .unwrap_err()
        .to_string();
    let g = golden("get_401_refresh_fails");
    assert_eq!(
        format!("error: {first}"),
        g["result"]["first_call"].as_str().unwrap()
    );
    // intended difference: the original's next call waits forever (g["result"]["second_call"])
    let second = tokio::time::timeout(
        Duration::from_secs(3),
        s.client.get(&s.url("/test/resource")),
    )
    .await;
    assert_eq!(second.expect("must not hang").unwrap()["ok"], true);
    assert_eq!(
        s.requests("/oauth-service/oauth/exchange/user/2.0")
            .await
            .len(),
        2
    );
}

#[tokio::test]
async fn parallel_401s_share_one_refresh() {
    let s = Setup::default().await;
    s.resource("AT2").await;
    Mock::given(method("POST"))
        .and(path("/oauth-service/oauth/exchange/user/2.0"))
        .respond_with(exchange_ok("AT2").set_delay(Duration::from_millis(300)))
        .mount(&s.server)
        .await;
    let (o1, o2) = tokens("AT_EXPIRED");
    s.client.load_tokens(o1, o2).await;
    let mut set = tokio::task::JoinSet::new();
    for _ in 0..5 {
        let (c, u) = (s.client.clone(), s.url("/test/resource"));
        set.spawn(async move { c.get(&u).await });
    }
    while let Some(r) = set.join_next().await {
        assert_eq!(r.unwrap().unwrap()["ok"], true);
    }
    let expired = s
        .requests("/test/resource")
        .await
        .iter()
        .filter(|r| hdr(r, "authorization").as_deref() == Some("Bearer AT_EXPIRED"))
        .count();
    assert_eq!(expired, 5, "all five were sent before the refresh finished");
    assert_eq!(
        s.requests("/oauth-service/oauth/exchange/user/2.0")
            .await
            .len(),
        1
    );
}

#[tokio::test]
async fn parallel_401s_all_get_the_refresh_error_then_a_new_call_retries() {
    let s = Setup::default().await;
    s.resource("AT2").await;
    Mock::given(method("POST"))
        .and(path("/oauth-service/oauth/exchange/user/2.0"))
        .respond_with(
            ResponseTemplate::new(500)
                .set_body_json(json!({"error": "exchange down"}))
                .set_delay(Duration::from_millis(300)),
        )
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&s.server)
        .await;
    Mock::given(method("POST"))
        .and(path("/oauth-service/oauth/exchange/user/2.0"))
        .respond_with(exchange_ok("AT2"))
        .with_priority(5)
        .mount(&s.server)
        .await;
    let (o1, o2) = tokens("AT_EXPIRED");
    s.client.load_tokens(o1, o2).await;
    let mut set = tokio::task::JoinSet::new();
    for _ in 0..5 {
        let (c, u) = (s.client.clone(), s.url("/test/resource"));
        set.spawn(async move { c.get(&u).await });
    }
    while let Some(r) = set.join_next().await {
        let e = r.unwrap().unwrap_err().to_string();
        assert_eq!(
            e,
            r#"ERROR: (500), Internal Server Error, {"error":"exchange down"}"#
        );
    }
    assert_eq!(
        s.requests("/oauth-service/oauth/exchange/user/2.0")
            .await
            .len(),
        1
    );
    assert_eq!(
        s.client.get(&s.url("/test/resource")).await.unwrap()["ok"],
        true
    );
    assert_eq!(
        s.requests("/oauth-service/oauth/exchange/user/2.0")
            .await
            .len(),
        2
    );
}

#[tokio::test]
async fn a_request_that_never_answers_times_out() {
    let s = Setup::new(Duration::from_millis(300), Duration::from_secs(5)).await;
    Mock::given(path("/slow"))
        .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(10)))
        .mount(&s.server)
        .await;
    let (o1, o2) = tokens("AT1");
    s.client.load_tokens(o1, o2).await;
    let started = std::time::Instant::now();
    let err = s.client.get(&s.url("/slow")).await.unwrap_err();
    assert!(started.elapsed() < Duration::from_secs(3));
    assert!(matches!(err, garmin_connect::Error::Transport(_)), "{err}");
}

#[tokio::test]
async fn a_transport_error_carries_a_source_and_never_the_url() {
    use std::error::Error as _;
    let s = Setup::new(Duration::from_secs(2), Duration::from_secs(5)).await;
    let (o1, o2) = tokens("AT1");
    s.client.load_tokens(o1, o2).await;
    // nothing listens on port 1; the query stands for a sign-in ticket
    let err = s
        .client
        .get("http://127.0.0.1:1/x?ticket=SECRET-TICKET")
        .await
        .unwrap_err();
    let garmin_connect::Error::Transport(inner) = &err else {
        panic!("expected a transport error, got {err}");
    };
    // Windows retries a refused connection until the timeout, so it may be either
    assert!(inner.is_connect() || inner.is_timeout());
    let mut chain = vec![format!("{err}"), format!("{err:?}")];
    let mut cause: Option<&(dyn std::error::Error + 'static)> = err.source();
    while let Some(c) = cause {
        chain.push(format!("{c}"));
        chain.push(format!("{c:?}"));
        cause = c.source();
    }
    assert!(err.source().is_some(), "Error::Transport has no source");
    for text in chain {
        assert!(!text.contains("SECRET-TICKET"), "the URL leaked: {text}");
    }
}

#[tokio::test]
async fn a_refresh_past_its_deadline_fails_and_the_next_call_recovers() {
    let s = Setup::new(Duration::from_secs(5), Duration::from_millis(300)).await;
    s.resource("AT2").await;
    Mock::given(method("POST"))
        .and(path("/oauth-service/oauth/exchange/user/2.0"))
        .respond_with(exchange_ok("AT2").set_delay(Duration::from_secs(10)))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&s.server)
        .await;
    Mock::given(method("POST"))
        .and(path("/oauth-service/oauth/exchange/user/2.0"))
        .respond_with(exchange_ok("AT2"))
        .with_priority(5)
        .mount(&s.server)
        .await;
    let (o1, o2) = tokens("AT_EXPIRED");
    s.client.load_tokens(o1, o2).await;
    let err = s.client.get(&s.url("/test/resource")).await.unwrap_err();
    assert_eq!(
        err.to_string(),
        "Garmin token refresh timed out after 300ms"
    );
    assert_eq!(
        s.client.tokens().await.oauth2.unwrap().access_token(),
        Some("AT_EXPIRED"),
        "old token kept"
    );
    assert_eq!(
        s.client.get(&s.url("/test/resource")).await.unwrap()["ok"],
        true
    );
}

#[tokio::test]
async fn a_caller_dropped_mid_refresh_does_not_strand_the_client() {
    let s = Setup::default().await;
    s.resource("AT2").await;
    Mock::given(method("POST"))
        .and(path("/oauth-service/oauth/exchange/user/2.0"))
        .respond_with(exchange_ok("AT2").set_delay(Duration::from_secs(10)))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&s.server)
        .await;
    Mock::given(method("POST"))
        .and(path("/oauth-service/oauth/exchange/user/2.0"))
        .respond_with(exchange_ok("AT2"))
        .with_priority(5)
        .mount(&s.server)
        .await;
    let (o1, o2) = tokens("AT_EXPIRED");
    s.client.load_tokens(o1, o2).await;
    // like vert's own deadline() around getSession: the caller gives up mid-refresh
    let dropped = tokio::time::timeout(
        Duration::from_millis(300),
        s.client.get(&s.url("/test/resource")),
    )
    .await;
    assert!(dropped.is_err());
    let next = tokio::time::timeout(
        Duration::from_secs(3),
        s.client.get(&s.url("/test/resource")),
    )
    .await;
    assert_eq!(next.expect("must not hang").unwrap()["ok"], true);
}

#[tokio::test]
async fn a_401_with_no_token_is_an_error() {
    let s = Setup::default().await;
    s.resource("AT1").await;
    let err = s.client.get(&s.url("/test/resource")).await.unwrap_err();
    assert_eq!(
        err.to_string(),
        "Garmin answered 401 and the client holds no OAuth2 token: log in first"
    );
}
