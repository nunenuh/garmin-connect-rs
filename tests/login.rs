//! Full login (consumer → SSO ticket → `OAuth1` → `OAuth2`), ported from `login`,
//! `fetchOauthConsumer`, `getOauth1Token` and `exchange` in `dist/common/HttpClient.js`
//! (garmin-connect 1.6.2), checked against the golden captures.

mod common;

use chrono::FixedOffset;
use garmin_connect::auth::Auth;
use garmin_connect::clock::Clock;
use garmin_connect::oauth1::{self, KeySecret};
use garmin_connect::token::{OAuth1Token, OAuth2Token};
use garmin_connect::{http, Urls};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Replays the nonces and time the capture used.
struct FixedClock {
    nonces: Mutex<Vec<String>>,
}

impl Clock for FixedClock {
    fn nonce(&self) -> String {
        self.nonces.lock().unwrap().remove(0)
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

fn html(body: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body.to_owned(), "text/html")
}

async fn fake_garmin(scenario: &str) -> MockServer {
    let s = common::fake_garmin().await;
    let consumer = if scenario == "login_consumer_404" {
        ResponseTemplate::new(404).set_body_raw("<Error>NoSuchKey</Error>", "application/xml")
    } else {
        ResponseTemplate::new(200)
            .set_body_json(json!({"consumer_key": "CK", "consumer_secret": "CS"}))
    };
    Mock::given(method("GET"))
        .and(path("/oauth_consumer.json"))
        .respond_with(consumer)
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path("/sso/embed"))
        .respond_with(html("<html>embed</html>"))
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path("/sso/signin"))
        .respond_with(html(
            r#"<input type="hidden" name="_csrf" value="CSRF123" />"#,
        ))
        .mount(&s)
        .await;
    Mock::given(method("POST"))
        .and(path("/sso/signin"))
        .respond_with(html(r#"<title>Success</title> embed?ticket=ST-TICKET-1";"#))
        .mount(&s)
        .await;
    let preauth = if scenario == "login_preauth_500" {
        ResponseTemplate::new(500).set_body_json(json!({"error": "preauth down"}))
    } else {
        ResponseTemplate::new(200)
            .set_body_raw("oauth_token=OT1&oauth_token_secret=OS1", "text/plain")
    };
    Mock::given(method("GET"))
        .and(path("/oauth-service/oauth/preauthorized"))
        .respond_with(preauth)
        .mount(&s)
        .await;
    let exchange = if scenario == "login_exchange_500" {
        ResponseTemplate::new(500).set_body_json(json!({"error": "exchange down"}))
    } else {
        ResponseTemplate::new(200).set_body_json(json!({
            "scope": "x", "jti": "j", "access_token": "AT1", "token_type": "Bearer",
            "refresh_token": "RT1", "expires_in": 3600, "refresh_token_expires_in": 7200
        }))
    };
    Mock::given(method("POST"))
        .and(path("/oauth-service/oauth/exchange/user/2.0"))
        .respond_with(exchange)
        .mount(&s)
        .await;
    s
}

/// Nonces in the order the capture's requests carry them (preauthorized, exchange).
fn recorded_nonces(g: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for r in g["requests"].as_array().unwrap() {
        for h in r["headers"].as_array().unwrap() {
            if h[0].as_str().unwrap().eq_ignore_ascii_case("authorization") {
                let v = h[1].as_str().unwrap();
                let start = v.find("oauth_nonce=\"").unwrap() + 13;
                out.push(v[start..start + 32].to_string());
            }
        }
        for q in r["query"].as_array().unwrap() {
            if q[0] == "oauth_nonce" {
                out.push(q[1].as_str().unwrap().to_string());
            }
        }
    }
    out
}

async fn run(scenario: &str) -> (garmin_connect::Result<()>, Auth, MockServer) {
    let g = golden(scenario);
    let server = fake_garmin(scenario).await;
    let urls = Urls::with_bases(
        &server.uri(),
        &server.uri(),
        "https://connect.garmin.com/modern",
    )
    .with_oauth_consumer_url(&format!("{}/oauth_consumer.json", server.uri()));
    let clock = Arc::new(FixedClock {
        nonces: Mutex::new(recorded_nonces(&g)),
    });
    let mut auth = Auth::new(
        http::client(std::time::Duration::from_secs(5)).unwrap(),
        urls,
        clock,
    );
    let out = auth
        .login("test-user@example.com", "test-pass word&+")
        .await;
    (out, auth, server)
}

fn host_of(path: &str) -> &'static str {
    if path.starts_with("/sso") {
        "sso.garmin.com"
    } else if path == "/oauth_consumer.json" {
        "thegarth.s3.amazonaws.com"
    } else {
        "connectapi.garmin.com"
    }
}

/// Same sequence of (method, host, path, non-OAuth query) as the capture; OAuth params
/// equal except the signature, which must be valid for the URL actually used.
async fn check_requests(scenario: &str, server: &MockServer) {
    let g = golden(scenario);
    let want = g["requests"].as_array().unwrap();
    let got = server.received_requests().await.unwrap();
    assert_eq!(got.len(), want.len(), "{scenario}: request count");
    for (i, (w, r)) in want.iter().zip(got.iter()).enumerate() {
        assert_eq!(r.method.as_str(), w["method"], "{scenario}#{i}");
        assert_eq!(host_of(r.url.path()), w["host"], "{scenario}#{i}");
        assert_eq!(r.url.path(), w["path"], "{scenario}#{i}");
        let ua = |hs: Vec<(String, String)>| {
            hs.into_iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("user-agent"))
                .map(|x| x.1)
        };
        let w_h: Vec<(String, String)> = w["headers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| (h[0].as_str().unwrap().into(), h[1].as_str().unwrap().into()))
            .collect();
        let r_h: Vec<(String, String)> = r
            .headers
            .iter()
            .map(|(k, v)| (k.as_str().into(), v.to_str().unwrap().into()))
            .collect();
        assert_eq!(
            ua(r_h.clone()),
            ua(w_h.clone()),
            "{scenario}#{i} user-agent"
        );

        if r.url.path() == "/oauth-service/oauth/preauthorized" {
            // non-OAuth query identical (login-url points at the fake SSO; map it back)
            let base_enc: String =
                url::form_urlencoded::byte_serialize(server.uri().as_bytes()).collect();
            let q = r
                .url
                .query()
                .unwrap()
                .replace(&base_enc, "https%3A%2F%2Fsso.garmin.com");
            assert_eq!(
                q,
                w["url"].as_str().unwrap().split_once('?').unwrap().1,
                "{scenario}#{i} query"
            );
            let auth = r_h
                .iter()
                .find(|(k, _)| k == "authorization")
                .unwrap()
                .1
                .clone();
            let want_auth = w_h
                .iter()
                .find(|(k, _)| k == "Authorization")
                .unwrap()
                .1
                .clone();
            let strip_sig = |s: &str| {
                s.split(", ")
                    .filter(|p| !p.starts_with("oauth_signature="))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            assert_eq!(
                strip_sig(&auth),
                strip_sig(&want_auth),
                "{scenario}#{i} oauth header"
            );
            let ts = 1765324800;
            let nonce = auth.split("oauth_nonce=\"").nth(1).unwrap()[..32].to_string();
            // wiremock reports the URL as http://localhost/…; rebuild what the client used.
            let used = format!(
                "{}{}?{}",
                server.uri(),
                r.url.path(),
                r.url.query().unwrap()
            );
            let expect = oauth1::sign(
                "GET",
                &used,
                &[],
                &KeySecret::new("CK", "CS"),
                None,
                &nonce,
                ts,
            )
            .unwrap();
            assert_eq!(
                auth,
                expect.to_header(),
                "{scenario}#{i} signature valid for the URL used"
            );
        }
        if r.url.path() == "/oauth-service/oauth/exchange/user/2.0" {
            let ct = r_h
                .iter()
                .find(|(k, _)| k == "content-type")
                .map(|x| x.1.as_str());
            assert_eq!(
                ct,
                Some("application/x-www-form-urlencoded"),
                "{scenario}#{i}"
            );
            assert!(r.body.is_empty(), "{scenario}#{i} body");
            let lengths: Vec<_> = r.headers.get_all("content-length").iter().collect();
            assert_eq!(
                lengths.len(),
                1,
                "{scenario}#{i} exactly one Content-Length"
            );
            assert_eq!(lengths[0], "0", "{scenario}#{i}");
            let q: Vec<(String, String)> = r
                .url
                .query_pairs()
                .map(|(k, v)| (k.into_owned(), v.into_owned()))
                .collect();
            let wq: Vec<(String, String)> = w["query"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| (p[0].as_str().unwrap().into(), p[1].as_str().unwrap().into()))
                .collect();
            let no_sig = |v: &[(String, String)]| {
                v.iter()
                    .filter(|(k, _)| k != "oauth_signature")
                    .cloned()
                    .collect::<Vec<_>>()
            };
            assert_eq!(no_sig(&q), no_sig(&wq), "{scenario}#{i} oauth query");
            let base = format!("{}{}", server.uri(), r.url.path());
            let nonce = q
                .iter()
                .find(|(k, _)| k == "oauth_nonce")
                .unwrap()
                .1
                .clone();
            let expect = oauth1::sign(
                "POST",
                &base,
                &[],
                &KeySecret::new("CK", "CS"),
                Some(&KeySecret::new("OT1", "OS1")),
                &nonce,
                1765324800,
            )
            .unwrap();
            assert_eq!(
                r.url.query().unwrap(),
                expect.to_query(),
                "{scenario}#{i} signature valid"
            );
        }
    }
}

#[tokio::test]
async fn login_gets_the_same_tokens_with_the_same_requests() {
    let (out, auth, server) = run("login_ok").await;
    out.unwrap();
    let g = golden("login_ok");
    let (o1, o2) = auth.tokens().export().unwrap();
    assert_eq!(serde_json::to_value(&o1).unwrap(), g["result"]["oauth1"]);
    assert_eq!(
        serde_json::to_string(&o2).unwrap(),
        serde_json::to_string(&g["result"]["oauth2"]).unwrap()
    );
    check_requests("login_ok", &server).await;
}

#[tokio::test]
async fn failures_match_the_original_errors_and_token_state() {
    for scenario in [
        "login_consumer_404",
        "login_preauth_500",
        "login_exchange_500",
    ] {
        let (out, auth, server) = run(scenario).await;
        let g = golden(scenario);
        assert_eq!(
            out.unwrap_err().to_string(),
            g["error"].as_str().unwrap(),
            "{scenario}"
        );
        let t = auth.tokens();
        let state = |present: bool| if present { "set" } else { "undefined" };
        let want = |v: &Value| if v == "undefined" { "undefined" } else { "set" };
        assert_eq!(
            state(t.oauth1.is_some()),
            want(&g["tokens_after"]["oauth1"]),
            "{scenario} oauth1"
        );
        assert_eq!(
            state(t.oauth2.is_some()),
            want(&g["tokens_after"]["oauth2"]),
            "{scenario} oauth2"
        );
        check_requests(scenario, &server).await;
    }
}

#[tokio::test]
async fn a_failed_exchange_clears_an_older_oauth2_token() {
    let g = golden("login_exchange_500");
    let server = fake_garmin("login_exchange_500").await;
    let urls = Urls::with_bases(
        &server.uri(),
        &server.uri(),
        "https://connect.garmin.com/modern",
    )
    .with_oauth_consumer_url(&format!("{}/oauth_consumer.json", server.uri()));
    let clock = Arc::new(FixedClock {
        nonces: Mutex::new(recorded_nonces(&g)),
    });
    let mut auth = Auth::new(
        http::client(std::time::Duration::from_secs(5)).unwrap(),
        urls,
        clock,
    );
    let old1 = OAuth1Token::from_map(
        json!({"oauth_token": "OLD", "oauth_token_secret": "S"})
            .as_object()
            .unwrap()
            .clone(),
    );
    let old2 = OAuth2Token::from_map(json!({"access_token": "OLD"}).as_object().unwrap().clone());
    auth.tokens_mut().load(old1, old2);
    assert!(auth.login("u", "p").await.is_err());
    assert!(auth.tokens().oauth2.is_none());
    assert_eq!(
        auth.tokens().oauth1.as_ref().unwrap().oauth_token(),
        Some("OT1")
    );
}

#[test]
fn preauthorized_body_is_parsed_like_qs() {
    let t = garmin_connect::auth::parse_oauth1_body(
        "oauth_token=a%2Bb&oauth_token_secret=c+d&mfa_token=&x=1&x=2",
    );
    assert_eq!(
        serde_json::to_value(&t).unwrap(),
        json!({"oauth_token": "a+b", "oauth_token_secret": "c d", "mfa_token": "", "x": ["1", "2"]})
    );
}

#[test]
fn qs_edge_cases_recorded_from_node() {
    // node: qs.parse("a&b=1")             -> {"a":"","b":"1"}
    // node: qs.parse("=x&c=%E0%A4%A&d=%zz") -> {"c":"%E0%A4%A","d":"%zz"}
    // node: qs.parse("k=1=2")             -> {"k":"1=2"}
    let p = |s: &str| serde_json::to_value(garmin_connect::auth::parse_oauth1_body(s)).unwrap();
    assert_eq!(p("a&b=1"), json!({"a": "", "b": "1"}));
    assert_eq!(
        p("=x&c=%E0%A4%A&d=%zz"),
        json!({"c": "%E0%A4%A", "d": "%zz"})
    );
    assert_eq!(p("k=1=2"), json!({"k": "1=2"}));
}

#[tokio::test]
async fn the_facade_sends_the_same_requests_as_the_original() {
    let g = golden("login_ok");
    let server = fake_garmin("login_ok").await;
    let gc = garmin_connect::GarminConnect::builder(garmin_connect::Credentials::new(
        "test-user@example.com",
        "test-pass word&+",
    ))
    .base_urls(
        &server.uri(),
        &server.uri(),
        "https://connect.garmin.com/modern",
    )
    .oauth_consumer_url(&format!("{}/oauth_consumer.json", server.uri()))
    .clock(Arc::new(FixedClock {
        nonces: Mutex::new(recorded_nonces(&g)),
    }))
    .build()
    .unwrap();
    gc.login().await.unwrap();
    check_requests("login_ok", &server).await;
}

#[tokio::test]
async fn a_consumer_without_a_key_is_refused_before_anything_is_signed() {
    let server = common::fake_garmin().await;
    Mock::given(method("GET"))
        .and(path("/oauth_consumer.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"consumer_key": ""})))
        .mount(&server)
        .await;
    let urls = Urls::with_bases(
        &server.uri(),
        &server.uri(),
        "https://connect.garmin.com/modern",
    )
    .with_oauth_consumer_url(&format!("{}/oauth_consumer.json", server.uri()));
    let clock = Arc::new(FixedClock {
        nonces: Mutex::new(Vec::new()),
    });
    let mut auth = Auth::new(
        http::client(std::time::Duration::from_secs(5)).unwrap(),
        urls,
        clock,
    );
    let err = auth.fetch_oauth_consumer().await.unwrap_err();
    assert_eq!(err.to_string(), "No OAUTH_CONSUMER");
}
