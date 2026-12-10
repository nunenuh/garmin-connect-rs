//! `uploadActivity` from `dist/garmin/GarminConnect.js:261-286` (garmin-connect
//! 1.6.2), checked against the golden captures (facts 12-13 from step 01 plus the
//! step 04 ones).

mod common;

use base64::Engine;
use chrono::FixedOffset;
use garmin_connect::clock::Clock;
use garmin_connect::{Credentials, GarminConnect};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

struct PinnedClock;

impl Clock for PinnedClock {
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

fn b64(s: &str) -> Vec<u8> {
    base64::engine::general_purpose::STANDARD.decode(s).unwrap()
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/fixtures")
        .join(name)
}

/// The random boundary token of a multipart body: 26 dashes plus 24 hex digits.
fn boundary_token(body: &str) -> String {
    let line = body.lines().next().expect("empty body");
    line.trim_start_matches('-')[..24].to_owned()
}

/// The upload result the capture's fake server answers.
fn upload_answer() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "detailedImportResult": {"uploadId": 1, "successes": [], "failures": []}
    }))
}

async fn fake_with_upload() -> (MockServer, GarminConnect) {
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
    for suffix in [".fit", ".GPX", ".tcx"] {
        Mock::given(method("POST"))
            .and(path(format!("/upload-service/upload/{suffix}")))
            .respond_with(upload_answer())
            .mount(&server)
            .await;
    }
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
    .clock(Arc::new(PinnedClock))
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

/// With the random boundary made equal, the sent body is the captured body.
fn assert_same_body(req: &wiremock::Request, golden_body: &[u8]) {
    assert_eq!(req.body.len(), golden_body.len(), "body length");
    let mine_raw = String::from_utf8_lossy(&req.body).into_owned();
    let theirs_raw = String::from_utf8_lossy(golden_body).into_owned();
    let mine = mine_raw.replace(&boundary_token(&mine_raw), "TOKEN");
    let theirs = theirs_raw.replace(&boundary_token(&theirs_raw), "TOKEN");
    assert_eq!(mine, theirs, "multipart body");
}

#[tokio::test]
async fn upload_fit_matches_the_original_byte_for_byte() {
    let g = golden("upload_fit");
    let (server, gc) = fake_with_upload().await;
    let result = gc
        .upload_activity(&fixture("upload_tiny.fit"), None)
        .await
        .unwrap();
    assert_eq!(result, g["result"]);
    let req = request_at(&server, "/upload-service/upload/.fit").await;
    assert_eq!(req.url.path(), g["requests"][0]["path"]);
    assert_same_body(
        &req,
        &b64(g["requests"][0]["body_base64"].as_str().unwrap()),
    );
}

#[tokio::test]
async fn upload_upper_gpx_keeps_the_url_case_and_the_gpx_content_type() {
    let g = golden("upload_upper_gpx");
    let (server, gc) = fake_with_upload().await;
    let result = gc
        .upload_activity(&fixture("upload_tiny.gpx"), Some("GPX"))
        .await
        .unwrap();
    assert_eq!(result, g["result"]);
    let req = request_at(&server, "/upload-service/upload/.GPX").await;
    assert_eq!(req.url.path(), g["requests"][0]["path"]);
    assert_same_body(
        &req,
        &b64(g["requests"][0]["body_base64"].as_str().unwrap()),
    );
}

/// The quirk from fact 12 refined by the step 04 capture: the part's Content-Type
/// comes from the file name, and the bundled mime table does not know `.tcx`.
#[tokio::test]
async fn upload_tcx_part_content_type_is_octet_stream() {
    let g = golden("upload_tcx");
    let (server, gc) = fake_with_upload().await;
    let result = gc
        .upload_activity(&fixture("upload_tiny.tcx"), Some("tcx"))
        .await
        .unwrap();
    assert_eq!(result, g["result"]);
    let req = request_at(&server, "/upload-service/upload/.tcx").await;
    let body = String::from_utf8_lossy(&req.body);
    assert!(body.contains("Content-Type: application/octet-stream"));
    assert!(!body.contains("tcx+xml"));
    assert_same_body(
        &req,
        &b64(g["requests"][0]["body_base64"].as_str().unwrap()),
    );
}

#[tokio::test]
async fn bad_formats_have_the_original_error_and_send_nothing() {
    let empty = golden("upload_empty_format");
    let invalid = golden("upload_invalid_format");
    let (server, gc) = fake_with_upload().await;
    let fit = fixture("upload_tiny.fit");
    assert_eq!(
        gc.upload_activity(&fit, Some(""))
            .await
            .unwrap_err()
            .to_string(),
        empty["error"]
    );
    assert_eq!(
        gc.upload_activity(&fit, Some("zip"))
            .await
            .unwrap_err()
            .to_string(),
        invalid["error"]
    );
    let uploads = server
        .received_requests()
        .await
        .unwrap()
        .into_iter()
        .filter(|r| r.url.path().starts_with("/upload-service"))
        .count();
    assert_eq!(uploads, 0, "no upload may be sent");
}

#[tokio::test]
async fn a_missing_file_is_an_io_error_and_sends_nothing() {
    let (server, gc) = fake_with_upload().await;
    let missing = fixture("nope.fit");
    let err = gc.upload_activity(&missing, Some("fit")).await.unwrap_err();
    assert!(err.to_string().contains("nope.fit"), "{}", err);
    let uploads = server
        .received_requests()
        .await
        .unwrap()
        .into_iter()
        .filter(|r| r.url.path().starts_with("/upload-service"))
        .count();
    assert_eq!(uploads, 0, "no upload may be sent");
}
