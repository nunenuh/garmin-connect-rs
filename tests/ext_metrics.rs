//! VO2 max, race predictions, endurance and hill score, fitness age (extensions). Paths
//! confirmed in `docs/endpoints.md`.

mod common;

use common::{client_for, day9, fake_garmin, served, served_status};
use serde_json::json;
use wiremock::matchers::{any, path};
use wiremock::{Mock, ResponseTemplate};

#[tokio::test]
async fn metric_reads_send_the_confirmed_requests() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_max_metrics(day9().unwrap(), None),
        "/metrics-service/metrics/maxmet/daily/2025-12-09/2025-12-10",
        None
    );
    check!(
        server,
        gc.get_max_metrics_latest(day9()),
        "/metrics-service/metrics/maxmet/latest/2025-12-09",
        None
    );
    check!(
        server,
        gc.get_endurance_score(day9().unwrap(), day9()),
        "/metrics-service/metrics/endurancescore",
        Some("startDate=2025-12-09&endDate=2025-12-09")
    );
    check!(
        server,
        gc.get_hill_score(day9().unwrap(), None),
        "/metrics-service/metrics/hillscore",
        Some("startDate=2025-12-09&endDate=2025-12-10")
    );
    check!(
        server,
        gc.get_fitness_age(day9()),
        "/fitnessage-service/fitnessage/v2/2025-12-09",
        None
    );
}

/// The race predictions are keyed by the profile's display name, read once and kept.
#[tokio::test]
async fn race_predictions_use_the_display_name_and_read_the_profile_once() {
    let server = fake_garmin().await;
    Mock::given(path("/userprofile-service/socialProfile"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"displayName": "test-display"})),
        )
        .mount(&server)
        .await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": 1})))
        .mount(&server)
        .await;
    let gc = client_for(&server).await;
    check!(
        server,
        gc.get_race_predictions(),
        "/metrics-service/metrics/racepredictions/latest/test-display",
        None
    );
    check!(
        server,
        gc.get_race_predictions(),
        "/metrics-service/metrics/racepredictions/latest/test-display",
        None
    );
    let profile_reads = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| r.url.path() == "/userprofile-service/socialProfile")
        .count();
    assert_eq!(profile_reads, 1);
}

#[tokio::test]
async fn a_profile_without_a_display_name_is_an_error() {
    for profile in [json!({"profileId": 1}), json!({"displayName": ""})] {
        let (_server, gc) = served(profile).await;
        let err = gc.get_race_predictions().await.unwrap_err().to_string();
        assert_eq!(
            err,
            "Error in getRacePredictions: The profile has no displayName"
        );
    }
}

#[tokio::test]
async fn errors_name_the_method() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    let d = day9().unwrap();
    let cases = [
        ("getMaxMetrics", gc.get_max_metrics(d, None).await),
        ("getMaxMetricsLatest", gc.get_max_metrics_latest(None).await),
        ("getEnduranceScore", gc.get_endurance_score(d, None).await),
        ("getHillScore", gc.get_hill_score(d, None).await),
        ("getFitnessAge", gc.get_fitness_age(None).await),
    ];
    for (name, got) in cases {
        assert_eq!(
            got.unwrap_err().to_string(),
            format!("Error in {name}: ERROR: (500), Internal Server Error, {{\"error\":\"boom\"}}")
        );
    }
}
