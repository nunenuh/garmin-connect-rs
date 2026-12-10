//! Heart-rate and power zones, FTP, lactate threshold, critical swim speed (extensions). Paths
//! confirmed in `docs/endpoints.md`. The critical swim speed answers an empty body when the
//! account has no swim data.

mod common;

use common::{day9, served, served_empty, served_status};
use serde_json::json;

#[tokio::test]
async fn zone_reads_send_the_confirmed_requests() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_heart_rate_zones(),
        "/biometric-service/heartRateZones",
        None
    );
    check!(
        server,
        gc.get_power_zones(),
        "/biometric-service/powerZones/sports/all",
        None
    );
    check!(
        server,
        gc.get_cycling_ftp(),
        "/biometric-service/biometric/latestFunctionalThresholdPower/CYCLING",
        None
    );
    check!(
        server,
        gc.get_lactate_threshold(),
        "/biometric-service/biometric/latestLactateThreshold",
        None
    );
    check!(
        server,
        gc.get_critical_swim_speed(day9()),
        "/biometric-service/criticalSwimSpeed/latest/2025-12-09",
        None
    );
}

#[tokio::test]
async fn no_swim_data_is_an_empty_string() {
    let (_server, gc) = served_empty().await;
    assert_eq!(gc.get_critical_swim_speed(None).await.unwrap(), json!(""));
}

#[tokio::test]
async fn errors_name_the_method() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    let cases = [
        ("getHeartRateZones", gc.get_heart_rate_zones().await),
        ("getPowerZones", gc.get_power_zones().await),
        ("getCyclingFtp", gc.get_cycling_ftp().await),
        ("getLactateThreshold", gc.get_lactate_threshold().await),
        (
            "getCriticalSwimSpeed",
            gc.get_critical_swim_speed(None).await,
        ),
    ];
    for (name, got) in cases {
        assert_eq!(
            got.unwrap_err().to_string(),
            format!("Error in {name}: ERROR: (500), Internal Server Error, {{\"error\":\"boom\"}}")
        );
    }
}
