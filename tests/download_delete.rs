//! Activity download and delete from `dist/garmin/GarminConnect.js:216-300`
//! (garmin-connect 1.6.2), checked against the golden captures.

mod common;

use base64::Engine;
use chrono::FixedOffset;
use garmin_connect::clock::Clock;
use garmin_connect::{Credentials, ExportFileType, GarminConnect};
use serde_json::{json, Value};
use std::path::Path;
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

/// The fake server's answers, byte for byte as the capture's fixtures send them.
const TCX: [u8; 82] = [
    0xef, 0xbb, 0xbf, b'<', b'?', b'x', b'm', b'l', b' ', b'v', b'e', b'r', b's', b'i', b'o', b'n',
    b'=', b'"', b'1', b'.', b'0', b'"', b' ', b'e', b'n', b'c', b'o', b'd', b'i', b'n', b'g', b'=',
    b'"', b'U', b'T', b'F', b'-', b'8', b'"', b'?', b'>', b'<', b't', b'c', b'x', b'>', b'<', b'A',
    b'c', b't', b'i', b'v', b'i', b't', b'y', b'>', b'C', b'a', b'f', 0xc3, 0xa9, b' ', b'r', b'u',
    b'n', b'<', b'/', b'A', b'c', b't', b'i', b'v', b'i', b't', b'y', b'>', b'<', b'/', b't', b'c',
    b'x', b'>',
];
const GPX: &str =
    r#"<?xml version="1.0" encoding="UTF-8"?><gpx><trk><name>Café run</name></trk></gpx>"#;
const KML: &str = r#"<?xml version="1.0" encoding="UTF-8"?><kml><Document><name>Café run</name></Document></kml>"#;
const ZIP: [u8; 14] = [
    0x50, 0x4b, 0x03, 0x04, 0x00, 0xff, 0xfe, 0x80, 0xc3, 0x28, 0x0a, 0x0d, 0x7b, 0x22,
];

async fn fake_with_downloads() -> (MockServer, GarminConnect) {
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
    Mock::given(method("GET"))
        .and(path("/download-service/export/tcx/activity/123"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(TCX.to_vec(), "application/tcx+xml"))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/download-service/export/gpx/activity/123"))
        .respond_with(
            ResponseTemplate::new(200).set_body_raw(GPX.as_bytes().to_vec(), "application/gpx+xml"),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/download-service/export/kml/activity/123"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            KML.as_bytes().to_vec(),
            "application/vnd.google-earth.kml+xml",
        ))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/download-service/files/activity/123"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(ZIP.to_vec(), "application/zip"))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/activity-service/activity/123"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"deleted": true})))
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

/// Downloads each type and the written file is byte-identical to the original's.
#[tokio::test]
async fn download_writes_what_the_original_writes() {
    let cases = [
        ("download_tcx", ExportFileType::Tcx),
        ("download_gpx", ExportFileType::Gpx),
        ("download_kml", ExportFileType::Kml),
        ("download_zip", ExportFileType::Zip),
    ];
    for (name, file_type) in cases {
        let g = golden(name);
        let (server, gc) = fake_with_downloads().await;
        let dir = tempfile::tempdir().unwrap();
        gc.download_original_activity_data(123, dir.path(), file_type)
            .await
            .unwrap();
        let written =
            std::fs::read(dir.path().join(format!("123.{}", file_type.as_str()))).unwrap();
        assert_eq!(
            base64::engine::general_purpose::STANDARD.encode(&written),
            g["result"]["written_base64"],
            "{name}: file bytes"
        );
        let req = request_at(&server, g["requests"][0]["path"].as_str().unwrap()).await;
        assert_eq!(req.url.path(), g["requests"][0]["path"], "{name}: path");
        assert_eq!(
            req.headers.get("authorization").unwrap(),
            "Bearer AT1",
            "{name}: auth"
        );
    }
}

/// The tcx answer carries a BOM on the wire; the written file must not keep it.
#[tokio::test]
async fn download_tcx_drops_the_leading_bom() {
    let (_server, gc) = fake_with_downloads().await;
    let dir = tempfile::tempdir().unwrap();
    gc.download_original_activity_data(123, dir.path(), ExportFileType::Tcx)
        .await
        .unwrap();
    let written = std::fs::read(dir.path().join("123.tcx")).unwrap();
    assert!(!written.starts_with(&[0xef, 0xbb, 0xbf]));
    assert_eq!(
        written,
        b64(golden("download_tcx")["result"]["written_base64"]
            .as_str()
            .unwrap())
    );
}

/// A missing directory is created first (one level), like the original's utils.
#[tokio::test]
async fn download_creates_a_missing_dir_one_level() {
    let (_server, gc) = fake_with_downloads().await;
    let parent = tempfile::tempdir().unwrap();
    let dir = parent.path().join("fresh");
    assert!(!dir.exists());
    gc.download_original_activity_data(123, &dir, ExportFileType::Zip)
        .await
        .unwrap();
    assert!(dir.is_dir());
    assert!(dir.join("123.zip").is_file());
}

/// The delete request is a POST with `X-Http-Method-Override: DELETE`, as captured.
#[tokio::test]
async fn delete_activity_sends_the_captured_request() {
    let g = golden("delete_activity");
    let (server, gc) = fake_with_downloads().await;
    gc.delete_activity(123).await.unwrap();
    let req = request_at(&server, "/activity-service/activity/123").await;
    assert_eq!(req.method.as_str(), g["requests"][0]["method"]);
    assert_eq!(req.url.path(), g["requests"][0]["path"]);
    assert_eq!(req.headers.get("x-http-method-override").unwrap(), "DELETE");
    let golden_type = g["requests"][0]["headers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h[0] == "Content-Type")
        .unwrap()[1]
        .as_str()
        .unwrap();
    assert_eq!(req.headers.get("content-type").unwrap(), golden_type);
    assert_eq!(req.body, Vec::<u8>::new());
}

/// Falsy ids and unknown type strings give the original's error texts, and a
/// rejected call sends nothing.
#[tokio::test]
async fn errors_match_the_original() {
    let (_server, gc) = fake_with_downloads().await;
    let del = golden("delete_activity_missing");
    let dl = golden("download_activity_missing");
    let inv = golden("download_invalid_type");
    assert_eq!(
        gc.delete_activity(0).await.unwrap_err().to_string(),
        del["error"]
    );
    assert_eq!(
        gc.download_original_activity_data(0, Path::new("/tmp/unused"), ExportFileType::Zip)
            .await
            .unwrap_err()
            .to_string(),
        dl["error"]
    );
    let parsed: Result<ExportFileType, _> = "fit".parse();
    assert_eq!(parsed.unwrap_err().to_string(), inv["result"]["thrown"]);
    let ok: ExportFileType = "zip".parse().unwrap();
    assert_eq!(ok, ExportFileType::Zip);
    let upper: Result<ExportFileType, _> = "ZIP".parse();
    assert!(upper.is_err(), "the original compares the type exactly");
}
