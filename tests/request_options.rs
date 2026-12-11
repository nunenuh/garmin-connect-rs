//! Request options the original passes through axios config: query `params`,
//! `responseType: 'arraybuffer'`, and the multipart upload body (`form-data`).
//! Checked against the golden captures of garmin-connect 1.6.2.

mod common;

use base64::Engine;
use chrono::FixedOffset;
use garmin_connect::clock::Clock;
use garmin_connect::http::{self, FilePart, HttpClient};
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

fn b64(s: &str) -> Vec<u8> {
    base64::engine::general_purpose::STANDARD.decode(s).unwrap()
}

/// The raw query string of the golden request `i`.
fn golden_query(g: &Value, i: usize) -> String {
    let url = g["requests"][i]["url"].as_str().unwrap();
    url.split_once('?')
        .map(|(_, q)| q.to_owned())
        .unwrap_or_default()
}

fn golden_header<'a>(g: &'a Value, i: usize, name: &str) -> &'a str {
    g["requests"][i]["headers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h[0].as_str().unwrap().eq_ignore_ascii_case(name))
        .unwrap()[1]
        .as_str()
        .unwrap()
}

const BINARY: [u8; 14] = [
    0x50, 0x4b, 0x03, 0x04, 0x00, 0xff, 0xfe, 0x80, 0xc3, 0x28, 0x0a, 0x0d, 0x7b, 0x22,
];

async fn setup(access: &str) -> (MockServer, HttpClient) {
    let server = common::fake_garmin().await;
    Mock::given(path("/oauth_consumer.json"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"consumer_key": "CK", "consumer_secret": "CS"})),
        )
        .mount(&server)
        .await;
    Mock::given(path("/oauth-service/oauth/exchange/user/2.0"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "scope": "x", "jti": "j", "access_token": "AT2", "token_type": "Bearer",
            "refresh_token": "RT1", "expires_in": 3600, "refresh_token_expires_in": 7200
        })))
        .mount(&server)
        .await;
    // Anything still carrying the expired token gets a 401, like the capture's fake server.
    Mock::given(header("authorization", "Bearer AT_EXPIRED"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({"error": "expired"})))
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(path("/test/resource"))
        .respond_with(|r: &wiremock::Request| {
            ResponseTemplate::new(200)
                .set_body_json(json!({"ok": true, "method": r.method.as_str()}))
        })
        .mount(&server)
        .await;
    Mock::given(path("/test/binary"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(BINARY.to_vec(), "application/zip"))
        .mount(&server)
        .await;
    Mock::given(path("/test/fail-binary"))
        .respond_with(ResponseTemplate::new(500).set_body_json(json!({"error": "boom"})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/upload-service/upload/.fit"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({"detailedImportResult": {"uploadId": 1, "successes": [], "failures": []}}),
        ))
        .mount(&server)
        .await;
    let urls = Urls::with_bases(
        &server.uri(),
        &server.uri(),
        "https://connect.garmin.com/modern",
    )
    .with_oauth_consumer_url(&format!("{}/oauth_consumer.json", server.uri()));
    let client = HttpClient::new(
        http::client(Duration::from_secs(5)).unwrap(),
        urls,
        Arc::new(FixedClock),
        Duration::from_secs(5),
    );
    let o1 = json!({"oauth_token": "OT1", "oauth_token_secret": "OS1"});
    let o2 = json!({"access_token": access, "refresh_token": "RT1", "expires_in": 3600});
    client
        .load_tokens(
            OAuth1Token::from_map(o1.as_object().unwrap().clone()),
            OAuth2Token::from_map(o2.as_object().unwrap().clone()),
        )
        .await;
    (server, client)
}

async fn requests(server: &MockServer, p: &str) -> Vec<wiremock::Request> {
    server
        .received_requests()
        .await
        .unwrap()
        .into_iter()
        .filter(|r| r.url.path() == p)
        .collect()
}

/// The params of the `get_params` capture, as the Rust caller writes them.
fn params() -> Vec<(&'static str, Option<&'static str>)> {
    vec![
        ("start", Some("0")),
        ("limit", Some("20")),
        ("activityType", None),
        ("subActivityType", None),
        ("q", Some("a b&c+d/é~*'()!:@$,;=?[]#%")),
        ("flag", Some("true")),
        ("ratio", Some("1.5")),
        ("empty", Some("")),
    ]
}

#[tokio::test]
async fn query_params_are_encoded_like_axios() {
    let (server, client) = setup("AT1").await;
    let url = format!("{}/test/resource", server.uri());
    let out = client.get_with_query(&url, &params()).await.unwrap();
    let g = golden("get_params");
    assert_eq!(out, g["result"]);
    let reqs = requests(&server, "/test/resource").await;
    assert_eq!(reqs[0].url.query().unwrap(), golden_query(&g, 0));
}

#[tokio::test]
async fn query_params_are_appended_to_an_existing_query() {
    let (server, client) = setup("AT1").await;
    let url = format!("{}/test/resource?x=1&a=b c", server.uri());
    client
        .get_with_query(&url, &[("y", Some("2"))])
        .await
        .unwrap();
    let g = golden("get_params_with_query");
    let reqs = requests(&server, "/test/resource").await;
    assert_eq!(reqs[0].url.query().unwrap(), golden_query(&g, 0));
}

#[tokio::test]
async fn query_params_survive_the_retry_after_a_refresh() {
    let (server, client) = setup("AT_EXPIRED").await;
    let url = format!("{}/test/resource", server.uri());
    let q = [("start", Some("0")), ("limit", Some("20"))];
    let out = client.get_with_query(&url, &q).await.unwrap();
    let g = golden("get_params_401_then_refresh");
    assert_eq!(out, g["result"]["response"]);
    let reqs = requests(&server, "/test/resource").await;
    assert_eq!(reqs.len(), 2);
    for (i, r) in reqs.iter().enumerate() {
        assert_eq!(r.url.query().unwrap(), golden_query(&g, [0, 3][i]));
    }
    assert_eq!(
        requests(&server, "/oauth-service/oauth/exchange/user/2.0")
            .await
            .len(),
        1
    );
}

#[tokio::test]
async fn bytes_come_back_exactly() {
    let (server, client) = setup("AT1").await;
    let out = client
        .get_bytes(&format!("{}/test/binary", server.uri()))
        .await
        .unwrap();
    assert_eq!(
        out,
        b64(golden("get_bytes")["result"]["base64"].as_str().unwrap())
    );
}

#[tokio::test]
async fn bytes_survive_the_retry_after_a_refresh() {
    let (server, client) = setup("AT_EXPIRED").await;
    let out = client
        .get_bytes(&format!("{}/test/binary", server.uri()))
        .await
        .unwrap();
    let g = golden("get_bytes_401_then_refresh");
    assert_eq!(out, b64(g["result"]["base64"].as_str().unwrap()));
    assert_eq!(requests(&server, "/test/binary").await.len(), 2);
}

#[tokio::test]
async fn a_failed_bytes_request_shows_the_body_as_a_node_buffer_like_the_original() {
    let (server, client) = setup("AT1").await;
    let err = client
        .get_bytes(&format!("{}/test/fail-binary", server.uri()))
        .await
        .unwrap_err();
    assert_eq!(err.to_string(), golden("get_bytes_500")["error"]);
}

#[tokio::test]
async fn text_bodies_stay_strings() {
    let (server, client) = setup("AT1").await;
    let xml = golden("get_text_xml")["result"].clone();
    Mock::given(path("/test/xml"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            xml.as_str().unwrap().as_bytes().to_vec(),
            "application/gpx+xml",
        ))
        .mount(&server)
        .await;
    let out = client
        .get(&format!("{}/test/xml", server.uri()))
        .await
        .unwrap();
    assert_eq!(out, xml);
}

fn fixture() -> Vec<u8> {
    std::fs::read(format!(
        "{}/tests/golden/fixtures/upload_tiny.fit",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn part(bytes: &[u8]) -> FilePart<'_> {
    FilePart::new(
        "userfile",
        "upload_tiny.fit",
        "application/octet-stream",
        bytes,
    )
}

/// The boundary from a `multipart/form-data; boundary=…` header.
fn boundary(content_type: &str) -> &str {
    content_type.split_once("boundary=").unwrap().1
}

/// Replace every `from` with `to` (same length) in raw bytes.
fn replace_bytes(hay: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let mut out = hay.to_vec();
    let mut i = 0;
    while i + from.len() <= out.len() {
        if &out[i..i + from.len()] == from {
            out[i..i + from.len()].copy_from_slice(to);
            i += from.len();
        } else {
            i += 1;
        }
    }
    out
}

/// Same bytes and headers as form-data sends, except the random boundary token.
fn assert_same_upload(r: &wiremock::Request, g: &Value, i: usize) {
    let golden_ct = golden_header(g, i, "content-type");
    let ct = r.headers.get("content-type").unwrap().to_str().unwrap();
    let (gb, b) = (boundary(golden_ct), boundary(ct));
    assert_eq!(b.len(), gb.len(), "boundary {b}");
    assert!(b.starts_with(&"-".repeat(26)) && b[26..].chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(ct.replace(b, gb), golden_ct);
    let golden_body = b64(g["requests"][i]["body_base64"].as_str().unwrap());
    assert_eq!(
        replace_bytes(&r.body, b.as_bytes(), gb.as_bytes()),
        golden_body
    );
    assert_eq!(
        r.headers.get("content-length").unwrap().to_str().unwrap(),
        golden_header(g, i, "content-length")
    );
}

#[tokio::test]
async fn a_file_upload_is_the_same_multipart_body_as_form_data() {
    let (server, client) = setup("AT1").await;
    let bytes = fixture();
    let url = format!("{}/upload-service/upload/.fit", server.uri());
    let out = client.post_multipart(&url, &part(&bytes)).await.unwrap();
    let g = golden("upload_fit");
    assert_eq!(out, g["result"]);
    let reqs = requests(&server, "/upload-service/upload/.fit").await;
    assert_eq!(reqs.len(), 1);
    assert_same_upload(&reqs[0], &g, 0);
}

/// Intended difference: the original re-sends an already-read file stream after a
/// refresh and never gets an answer (`upload_401_then_refresh`). The port re-sends
/// the same bytes and gets the upload through.
#[tokio::test]
async fn an_upload_after_a_refresh_resends_the_file_unlike_the_original() {
    let g = golden("upload_401_then_refresh");
    assert_eq!(g["error"], "no answer after 1500ms");
    let (server, client) = setup("AT_EXPIRED").await;
    let bytes = fixture();
    let url = format!("{}/upload-service/upload/.fit", server.uri());
    let out = client.post_multipart(&url, &part(&bytes)).await.unwrap();
    assert_eq!(out, golden("upload_fit")["result"]);
    let reqs = requests(&server, "/upload-service/upload/.fit").await;
    assert_eq!(reqs.len(), 2);
    assert_same_upload(&reqs[0], &g, 0);
    assert_eq!(reqs[0].body, reqs[1].body);
}

#[tokio::test]
async fn a_file_name_is_escaped_like_form_data() {
    let (server, client) = setup("AT1").await;
    let bytes = fixture();
    let url = format!("{}/upload-service/upload/.fit", server.uri());
    let p = FilePart::new(
        "userfile",
        "run \"café\"\r\nx.fit",
        "application/octet-stream",
        &bytes,
    );
    client.post_multipart(&url, &p).await.unwrap();
    let reqs = requests(&server, "/upload-service/upload/.fit").await;
    assert_same_upload(&reqs[0], &golden("upload_odd_name"), 0);
}

#[tokio::test]
async fn a_line_break_in_the_content_type_cannot_start_another_header() {
    let (server, client) = setup("AT1").await;
    let url = format!("{}/upload-service/upload/.fit", server.uri());
    let p = FilePart::new(
        "userfile",
        "a.fit",
        "application/octet-stream\r\nX-Injected: yes",
        b"x",
    );
    client.post_multipart(&url, &p).await.unwrap();
    let reqs = requests(&server, "/upload-service/upload/.fit").await;
    let body = String::from_utf8_lossy(&reqs[0].body).into_owned();
    assert!(
        !body.contains("\r\nX-Injected: yes"),
        "the header was injected: {body}"
    );
    assert!(body.contains("Content-Type: application/octet-streamX-Injected: yes\r\n\r\n"));
}

#[tokio::test]
async fn a_utf8_bom_is_dropped_from_text_like_axios() {
    let (server, client) = setup("AT1").await;
    let mut body = vec![0xef, 0xbb, 0xbf];
    body.extend_from_slice("<gpx><name>Café</name></gpx>".as_bytes());
    Mock::given(path("/test/bom"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(body, "application/gpx+xml"))
        .mount(&server)
        .await;
    let out = client
        .get(&format!("{}/test/bom", server.uri()))
        .await
        .unwrap();
    assert_eq!(out, golden("get_text_bom")["result"]["text"]);
}
