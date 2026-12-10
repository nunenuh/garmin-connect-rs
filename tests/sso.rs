//! SSO login ticket, ported from `getLoginTicket` and the `handle*` checks in
//! `dist/common/HttpClient.js:273-368` (garmin-connect 1.6.2). Each scenario replays the
//! fake-server answers used by tools/golden/capture.mjs and compares what the Rust port
//! sends with what the JavaScript library sent.

mod common;

use garmin_connect::{http, sso, Urls};
use serde_json::Value;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const TICKET: &str = r#"var response_url = "https://sso.garmin.com/sso/embed?ticket=ST-TICKET-1";"#;

fn page(title: &str, extra: &str) -> String {
    format!("<html><head><title>{title}</title></head><body>{extra}</body></html>")
}

fn html(status: u16, body: String) -> ResponseTemplate {
    ResponseTemplate::new(status).set_body_raw(body, "text/html")
}

async fn fake_sso(scenario: &str) -> MockServer {
    let server = common::fake_garmin().await;
    let embed = if scenario == "login_embed_500" {
        html(500, "<h1>down</h1>".into())
    } else {
        html(200, page("embed", "")).insert_header("set-cookie", "GARMIN-SSO=cookie1; Path=/")
    };
    Mock::given(method("GET"))
        .and(path("/sso/embed"))
        .respond_with(embed)
        .mount(&server)
        .await;
    let csrf = if scenario == "login_no_csrf" {
        ""
    } else {
        r#"<input type="hidden" name="_csrf" value="CSRF123" />"#
    };
    Mock::given(method("GET"))
        .and(path("/sso/signin"))
        .respond_with(html(200, page("GARMIN Authentication Application", csrf)))
        .mount(&server)
        .await;
    let signin = match scenario {
        "login_account_locked" => page(
            "GARMIN Authentication Application",
            r#"var status="LOCKED";"#,
        ),
        "login_account_locked_spaces" => {
            page("Success", &format!(r#"var status = "LOCKED"; {TICKET}"#))
        }
        "login_update_phone" => page("Update Phone Number", ""),
        "login_no_ticket" => page("GARMIN Authentication Application", "Invalid sign in"),
        _ => page("Success", TICKET),
    };
    Mock::given(method("POST"))
        .and(path("/sso/signin"))
        .respond_with(html(200, signin))
        .mount(&server)
        .await;
    server
}

fn golden(name: &str) -> Value {
    let p = format!("{}/tests/golden/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

/// Transport details that differ by HTTP client and carry no meaning for Garmin.
const TRANSPORT: [&str; 4] = ["host", "connection", "content-length", "accept-encoding"];

fn boundary(content_type: &str) -> Option<&str> {
    content_type.split("boundary=").nth(1)
}

/// Headers as sorted (lowercase name, value), multipart boundary replaced by BOUNDARY.
fn headers_of(pairs: impl Iterator<Item = (String, String)>) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = pairs
        .map(|(k, val)| (k.to_ascii_lowercase(), val))
        .filter(|(k, _)| !TRANSPORT.contains(&k.as_str()))
        .map(|(k, val)| match boundary(&val) {
            Some(b) if k == "content-type" => (k, val.replace(b, "BOUNDARY")),
            _ => (k, val),
        })
        .collect();
    v.sort();
    v
}

/// The multipart body with the boundary replaced, and form-data's boundary dashes
/// (`--` + 26 dashes + hex) and reqwest's treated alike.
fn body_of(body: &str, content_type: Option<&str>) -> String {
    match content_type.and_then(boundary) {
        Some(b) => body.replace(b, "BOUNDARY"),
        None => body.to_string(),
    }
}

async fn check_against_golden(scenario: &str, server: &MockServer) {
    let g = golden(scenario);
    // request 0 in the capture is the consumer fetch (step 07); the SSO part follows.
    let want: Vec<&Value> = g["requests"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["host"] == "sso.garmin.com")
        .collect();
    let got = server.received_requests().await.unwrap();
    // The fake server stands in for https://sso.garmin.com; map its address back.
    let base = server.uri();
    let base_enc: String = url::form_urlencoded::byte_serialize(base.as_bytes()).collect();
    let real = |s: &str| {
        s.replace(&base_enc, "https%3A%2F%2Fsso.garmin.com")
            .replace(&base, "https://sso.garmin.com")
    };
    assert_eq!(got.len(), want.len(), "{scenario}: number of SSO requests");
    for (i, (w, r)) in want.iter().zip(got.iter()).enumerate() {
        let w_url = w["url"]
            .as_str()
            .unwrap()
            .trim_start_matches("https://sso.garmin.com");
        let r_url = match r.url.query() {
            Some(q) => format!("{}?{q}", r.url.path()),
            None => r.url.path().to_string(),
        };
        assert_eq!(
            r.method.as_str(),
            w["method"].as_str().unwrap(),
            "{scenario}#{i} method"
        );
        assert_eq!(real(&r_url), w_url, "{scenario}#{i} url");
        let w_headers = headers_of(
            w["headers"]
                .as_array()
                .unwrap()
                .iter()
                .map(|h| (h[0].as_str().unwrap().into(), h[1].as_str().unwrap().into())),
        );
        let r_headers = headers_of(
            r.headers
                .iter()
                .map(|(k, v)| (k.as_str().to_string(), real(v.to_str().unwrap()))),
        );
        assert_eq!(r_headers, w_headers, "{scenario}#{i} headers");
        let w_ct = w_headers
            .iter()
            .find(|(k, _)| k == "content-type")
            .map(|_| {
                w["headers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|h| h[0].as_str().unwrap().eq_ignore_ascii_case("content-type"))
                    .unwrap()[1]
                    .as_str()
                    .unwrap()
                    .to_string()
            });
        let r_ct = r
            .headers
            .get("content-type")
            .map(|v| v.to_str().unwrap().to_string());
        assert_eq!(
            body_of(&String::from_utf8_lossy(&r.body), r_ct.as_deref()),
            body_of(w["body_utf8"].as_str().unwrap(), w_ct.as_deref()),
            "{scenario}#{i} body"
        );
    }
}

fn urls(server: &MockServer) -> Urls {
    Urls::with_bases(
        &server.uri(),
        "http://127.0.0.1:1/api-not-used",
        "https://connect.garmin.com/modern",
    )
}

async fn run(scenario: &str) -> (garmin_connect::Result<String>, MockServer) {
    let server = fake_sso(scenario).await;
    let client = http::client(std::time::Duration::from_secs(5)).unwrap();
    let out = sso::login_ticket(
        &client,
        &urls(&server),
        "test-user@example.com",
        "test-pass word&+",
    )
    .await;
    (out, server)
}

#[tokio::test]
async fn ok_returns_the_ticket_and_sends_what_the_original_sent() {
    let (out, server) = run("login_ok").await;
    assert_eq!(out.unwrap(), "ST-TICKET-1");
    check_against_golden("login_ok", &server).await;
}

#[tokio::test]
async fn error_scenarios_match_the_original_texts_and_requests() {
    for scenario in [
        "login_no_csrf",
        "login_no_ticket",
        "login_account_locked",
        "login_update_phone",
        "login_embed_500",
    ] {
        let (out, server) = run(scenario).await;
        let err = out.unwrap_err().to_string();
        assert_eq!(
            err,
            golden(scenario)["error"].as_str().unwrap(),
            "{scenario}"
        );
        assert!(!err.contains("test-pass"), "{scenario}: password leaked");
        check_against_golden(scenario, &server).await;
    }
}

#[tokio::test]
async fn spaced_lock_status_is_not_detected_like_the_original() {
    let (out, server) = run("login_account_locked_spaces").await;
    assert_eq!(out.unwrap(), "ST-TICKET-1");
    check_against_golden("login_account_locked_spaces", &server).await;
}

#[tokio::test]
async fn no_cookie_is_sent_back() {
    let (_server, server) = run("login_ok").await;
    for r in server.received_requests().await.unwrap() {
        assert!(r.headers.get("cookie").is_none());
    }
}
