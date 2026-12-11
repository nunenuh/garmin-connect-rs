//! A delete files its day in the account's time zone, like the add does. Checked on a real
//! account (`docs/real-account.md`): an entry made at 20:00 UTC is the next day in Jakarta, and
//! a delete with the UTC day answers 2xx and removes nothing.

mod common;

use chrono::{DateTime, TimeZone, Utc};
use common::{client_for, fake_garmin};
use serde_json::json;
use wiremock::matchers::{any, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// 20:00 UTC on 10 December 2026: still the 10th in UTC, already the 11th in Jakarta.
fn evening() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 10, 20, 0, 0).unwrap()
}

async fn server() -> MockServer {
    let s = fake_garmin().await;
    Mock::given(path("/userprofile-service/socialProfile"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "displayName": "test-display", "profileId": 4242
        })))
        .mount(&s)
        .await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .mount(&s)
        .await;
    s
}

async fn paths(s: &MockServer) -> Vec<String> {
    s.received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| r.url.path().to_owned())
        .collect()
}

#[tokio::test]
async fn deleting_a_weigh_in_uses_the_day_in_the_given_zone() {
    let s = server().await;
    let gc = client_for(&s).await;
    gc.delete_weigh_in(77, evening(), "Asia/Jakarta")
        .await
        .unwrap();
    gc.delete_weigh_in(77, evening(), "UTC").await.unwrap();
    let got = paths(&s).await;
    assert!(
        got.contains(&"/weight-service/weight/2026-12-11/byversion/77".to_owned()),
        "{got:?}"
    );
    assert!(
        got.contains(&"/weight-service/weight/2026-12-10/byversion/77".to_owned()),
        "{got:?}"
    );
}

#[tokio::test]
async fn deleting_a_blood_pressure_reading_uses_the_day_in_the_given_zone() {
    let s = server().await;
    let gc = client_for(&s).await;
    gc.delete_blood_pressure(5, evening(), "Asia/Jakarta")
        .await
        .unwrap();
    let got = paths(&s).await;
    assert!(
        got.contains(&"/bloodpressure-service/bloodpressure/2026-12-11/5".to_owned()),
        "{got:?}"
    );
}

#[tokio::test]
async fn deleting_and_moving_a_nap_use_the_day_in_the_given_zone() {
    let s = server().await;
    let gc = client_for(&s).await;
    gc.delete_nap(evening(), evening(), "Asia/Jakarta")
        .await
        .unwrap();
    // the nap is not on Garmin's list here, so the move stops after the read; the read's day is the point
    let _ = gc
        .set_nap_window(
            evening(),
            evening(),
            evening(),
            evening() + chrono::Duration::minutes(10),
            "Asia/Jakarta",
        )
        .await;
    let got = paths(&s).await;
    let ms = evening().timestamp_millis();
    assert!(
        got.contains(&format!("/sleep-service/sleep/nap/2026-12-11/{ms}")),
        "{got:?}"
    );
    assert!(
        got.contains(&"/sleep-service/sleep/naps/2026-12-11".to_owned()),
        "{got:?}"
    );
}

#[tokio::test]
async fn an_unknown_zone_is_refused_before_a_request() {
    let s = server().await;
    let gc = client_for(&s).await;
    let err = gc
        .delete_weigh_in(77, evening(), "Mars/Base")
        .await
        .unwrap_err();
    assert!(
        err.to_string().starts_with("Error in deleteWeighIn: "),
        "{err}"
    );
    assert_eq!(paths(&s).await, Vec::<String>::new());
}
