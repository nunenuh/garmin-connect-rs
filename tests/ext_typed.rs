//! The typed health and training metrics reads: each is the `Value` method read as a struct.
//! The fixtures (`tests/golden/metrics_fixtures.json`) are synthetic: one value of the recorded
//! kind for every key a real account's answer has (`tools/gen_shapes.mjs`); no real data.

mod common;

use common::{client_for, day9, fake_garmin, last_request, served};
use garmin_connect::types::UnknownFields;
use garmin_connect::{Error, GarminConnect};
use serde_json::{json, Value};
use wiremock::matchers::{any, path};
use wiremock::{Mock, ResponseTemplate};

fn fixture(name: &str) -> Value {
    let p = format!(
        "{}/tests/golden/metrics_fixtures.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let all: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    all[name]["body"].clone()
}

/// Serve the fixture, call the typed method: the same JSON comes back and no key is unknown.
macro_rules! round_trip {
    ($name:expr, $gc:ident => $call:expr) => {{
        let body = fixture($name);
        assert!(!body.is_null(), "no fixture for {}", $name);
        let (_server, $gc) = served(body.clone()).await;
        let got = $call.await.unwrap_or_else(|e| panic!("{}: {e}", $name));
        assert_eq!(serde_json::to_value(&got).unwrap(), body, "{}", $name);
        assert_eq!(got.unknown_fields(), 0, "{}", $name);
    }};
}

#[tokio::test]
async fn health_reads_round_trip() {
    round_trip!("HrvData", gc => gc.get_hrv_data_typed(day9()));
    round_trip!("StressData", gc => gc.get_stress_data_typed(day9()));
    round_trip!("BodyBatteryDay", gc => gc.get_body_battery_typed(day9(), day9()));
    round_trip!("BodyBatteryEvent", gc => gc.get_body_battery_events_typed(day9()));
    round_trip!("RespirationData", gc => gc.get_respiration_data_typed(day9()));
    round_trip!("Spo2Data", gc => gc.get_spo2_data_typed(day9()));
    round_trip!("HealthStatus", gc => gc.get_health_status_typed(day9()));
}

#[tokio::test]
async fn training_reads_round_trip() {
    round_trip!("TrainingReadiness", gc => gc.get_training_readiness_typed(day9()));
    round_trip!("TrainingStatus", gc => gc.get_training_status_typed(day9()));
    round_trip!("DailyTrainingStatus", gc => gc.get_daily_training_status_typed(day9()));
    round_trip!("TrainingLoadBalance", gc => gc.get_training_load_balance_typed(day9()));
    round_trip!("MaxMetricsLatest", gc => gc.get_max_metrics_latest_typed(day9()));
    round_trip!("EnduranceScore", gc => gc.get_endurance_score_typed(day9().unwrap(), day9()));
    round_trip!("HillScore", gc => gc.get_hill_score_typed(day9().unwrap(), day9()));
    round_trip!("FitnessAge", gc => gc.get_fitness_age_typed(day9()));
}

#[tokio::test]
async fn zone_reads_round_trip() {
    round_trip!("HeartRateZones", gc => gc.get_heart_rate_zones_typed());
    round_trip!("PowerZone", gc => gc.get_power_zones_typed());
    round_trip!("CyclingFtp", gc => gc.get_cycling_ftp_typed());
    round_trip!("LactateThreshold", gc => gc.get_lactate_threshold_typed());
}

/// The race predictions are keyed by the display name, so the profile answers first.
async fn with_profile(body: Value) -> (wiremock::MockServer, GarminConnect) {
    let server = fake_garmin().await;
    Mock::given(path("/userprofile-service/socialProfile"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"displayName": "test-display"})),
        )
        .mount(&server)
        .await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&server)
        .await;
    let gc = client_for(&server).await;
    (server, gc)
}

#[tokio::test]
async fn race_predictions_round_trip() {
    let body = fixture("RacePredictions");
    let (_server, gc) = with_profile(body.clone()).await;
    let got = gc.get_race_predictions_typed().await.unwrap();
    assert_eq!(serde_json::to_value(&got).unwrap(), body);
    assert_eq!(got.unknown_fields(), 0);
}

/// The typed method sends the request the `Value` method sends.
#[tokio::test]
async fn typed_reads_send_the_same_requests() {
    let (server, gc) = served(json!({})).await;
    gc.get_hrv_data_typed(day9()).await.unwrap();
    assert_eq!(
        last_request(&server).await,
        ("GET".into(), "/hrv-service/hrv/2025-12-09".into(), None)
    );
    gc.get_hill_score_typed(day9().unwrap(), None)
        .await
        .unwrap();
    assert_eq!(
        last_request(&server).await,
        (
            "GET".into(),
            "/metrics-service/metrics/hillscore".into(),
            Some("startDate=2025-12-09&endDate=2025-12-10".into())
        )
    );
    gc.get_power_zones_typed().await.unwrap_err();
    assert_eq!(
        last_request(&server).await.1,
        "/biometric-service/powerZones/sports/all"
    );
}

/// A key the shape does not know is kept and counted, not lost.
#[tokio::test]
async fn unknown_keys_are_kept_and_counted() {
    let mut body = fixture("HrvData");
    body["aBrandNewKey"] = json!(7);
    body["hrvSummary"]["anotherNewKey"] = json!("x");
    let (_server, gc) = served(body.clone()).await;
    let got = gc.get_hrv_data_typed(day9()).await.unwrap();
    assert_eq!(got.unknown_fields(), 2);
    assert_eq!(serde_json::to_value(&got).unwrap(), body);
}

/// A field of the wrong kind is an error that names the type and the path.
#[tokio::test]
async fn a_response_that_does_not_fit_names_the_field() {
    let mut body = fixture("HrvData");
    body["hrvSummary"]["weeklyAvg"] = json!("high");
    let (_server, gc) = served(body).await;
    let err = gc.get_hrv_data_typed(day9()).await.unwrap_err();
    assert!(matches!(err, Error::Typed { .. }), "{err}");
    let text = err.to_string();
    assert!(
        text.starts_with("The response is not a HrvData: hrvSummary.weeklyAvg: "),
        "{text}"
    );
}

/// A failed request is the same error as the `Value` method gives.
#[tokio::test]
async fn a_failed_request_is_not_a_typed_error() {
    let (_server, gc) = common::served_status(500, json!({})).await;
    let err = gc.get_stress_data_typed(day9()).await.unwrap_err();
    assert!(!matches!(err, Error::Typed { .. }), "{err}");
}

/// A gap in a series (a `null` among numbers) loads and is written back as a `null`.
#[tokio::test]
async fn a_gap_in_a_series_is_kept() {
    let mut body = fixture("RespirationData");
    body["respirationAveragesValuesArray"] = json!([[1, 2, null], [3, 4, 5]]);
    let (_server, gc) = served(body.clone()).await;
    let got = gc.get_respiration_data_typed(day9()).await.unwrap();
    assert_eq!(serde_json::to_value(&got).unwrap(), body);
}

/// Before the day has data, Garmin answers with an empty body, which is not a `HrvData`.
#[tokio::test]
async fn an_empty_answer_is_a_typed_error() {
    let (_server, gc) = common::served_empty().await;
    let err = gc.get_hrv_data_typed(day9()).await.unwrap_err();
    assert!(
        err.to_string()
            .starts_with("The response is not a HrvData: "),
        "{err}"
    );
}
