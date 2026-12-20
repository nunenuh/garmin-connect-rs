//! `day_instant`: a `YYYY-MM-DD` string becomes an instant that every date-taking method reads
//! as that same day, in any zone, and a bad string is refused before any request.

mod common;

use common::{fake_garmin, last_request, Frozen};
use garmin_connect::{Credentials, GarminConnect};
use serde_json::json;
use std::sync::Arc;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(server: &MockServer, zone: Option<&str>) -> GarminConnect {
    let mut b = GarminConnect::builder(no_login())
        .base_urls(
            &server.uri(),
            &server.uri(),
            "https://connect.garmin.com/modern",
        )
        .clock(Arc::new(Frozen));
    if let Some(z) = zone {
        b = b.time_zone(z);
    }
    b.build().unwrap()
}

async fn server() -> MockServer {
    let s = fake_garmin().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": 1})))
        .mount(&s)
        .await;
    s
}

#[tokio::test]
async fn the_day_comes_back_unchanged_in_every_zone() {
    let s = server().await;
    let days = [
        "2025-12-09",
        "2026-03-08", // US clocks go forward
        "2026-11-01", // US clocks go back
        "2026-10-04", // Lord Howe: a half-hour change
        "2025-12-31",
        "2024-02-29",
        "2026-01-01",
    ];
    let zones = [
        None, // the process zone (UTC in these tests)
        Some("UTC"),
        Some("Pacific/Kiritimati"), // UTC+14
        Some("Pacific/Pago_Pago"),  // UTC-11
        Some("America/New_York"),
        Some("Australia/Lord_Howe"),
        Some("Asia/Kolkata"),
        Some("Asia/Jakarta"),
    ];
    for zone in zones {
        let gc = client(&s, zone);
        gc.load_token(
            garmin_connect::token::OAuth1Token::from_map(
                json!({"oauth_token": "a", "oauth_token_secret": "b"})
                    .as_object()
                    .unwrap()
                    .clone(),
            ),
            garmin_connect::token::OAuth2Token::from_map(
                json!({"access_token": "a", "refresh_token": "b", "expires_in": 3600})
                    .as_object()
                    .unwrap()
                    .clone(),
            ),
        )
        .await;
        for day in days {
            gc.get_hrv_data(Some(gc.day_instant(day).unwrap()))
                .await
                .unwrap();
            assert_eq!(
                last_request(&s).await.1,
                format!("/hrv-service/hrv/{day}"),
                "zone {zone:?} day {day}"
            );
        }
    }
}

#[tokio::test]
async fn ranges_and_filters_take_the_instants_too() {
    let s = server().await;
    let gc = client(&s, Some("Pacific/Kiritimati"));
    let (a, b) = (
        gc.day_instant("2025-12-01").unwrap(),
        gc.day_instant("2025-12-09").unwrap(),
    );
    gc.get_body_battery(Some(a), Some(b)).await.unwrap();
    assert_eq!(
        last_request(&s).await.2.as_deref(),
        Some("startDate=2025-12-01&endDate=2025-12-09")
    );
    gc.get_max_metrics(a, Some(b)).await.unwrap();
    assert_eq!(
        last_request(&s).await.1,
        "/metrics-service/metrics/maxmet/daily/2025-12-01/2025-12-09"
    );
}

#[tokio::test]
async fn a_bad_day_is_refused_before_any_request() {
    let s = server().await;
    let gc = client(&s, None);
    for bad in [
        "",
        "2025-12-9",
        "2025-2-09",
        "25-12-09",
        "2025/12/09",
        "2025-13-01",
        "2025-02-30",
        "2023-02-29",
        "2025-12-09 ",
        " 2025-12-09",
        "2025-12-09T00:00:00Z",
        "２０２５-12-09",
        "abcd-ef-gh",
    ] {
        let err = gc.day_instant(bad).unwrap_err().to_string();
        assert!(
            err.starts_with("Error in dayInstant: day must be a date as YYYY-MM-DD"),
            "{bad:?}: {err}"
        );
    }
    assert!(s.received_requests().await.unwrap().is_empty());
}

/// A process whose local zone is `Tz` (not set through the builder).
struct ProcessZone(chrono_tz::Tz);
impl garmin_connect::clock::Clock for ProcessZone {
    fn nonce(&self) -> String {
        "n".into()
    }
    fn timestamp(&self) -> u64 {
        0
    }
    fn now_ms(&self) -> i64 {
        1_765_324_800_000
    }
    fn offset_at(&self, ms: i64) -> chrono::FixedOffset {
        use chrono::{Offset, TimeZone};
        self.0.timestamp_millis_opt(ms).unwrap().offset().fix()
    }
}

#[tokio::test]
async fn the_day_comes_back_unchanged_in_a_process_zone_too() {
    let s = server().await;
    for zone in [
        "America/New_York",
        "Australia/Lord_Howe",
        "Pacific/Kiritimati",
        "Asia/Jakarta",
    ] {
        let gc = GarminConnect::builder(no_login())
            .base_urls(&s.uri(), &s.uri(), "https://connect.garmin.com/modern")
            .clock(Arc::new(ProcessZone(zone.parse().unwrap())))
            .build()
            .unwrap();
        for day in [
            "2025-12-09",
            "2026-03-08",
            "2026-11-01",
            "2026-10-04",
            "2026-04-05",
        ] {
            gc.get_hrv_data(Some(gc.day_instant(day).unwrap()))
                .await
                .unwrap();
            assert_eq!(
                last_request(&s).await.1,
                format!("/hrv-service/hrv/{day}"),
                "{zone} {day}"
            );
        }
    }
}

/// Credentials that are never used to sign in (these tests load no login and send none). Read
/// from the environment so that no password-looking literal sits in the code.
fn no_login() -> Credentials {
    Credentials::new(
        std::env::var("GC_TEST_USER").unwrap_or_default(),
        std::env::var("GC_TEST_SECRET").unwrap_or_default(),
    )
}
