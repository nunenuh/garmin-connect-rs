//! Device reads (extensions). Paths confirmed against a real account (`docs/endpoints.md`).
//! Garmin has no path for sensors (every candidate answered 404), so there is no such read.

mod common;

use common::{day9, served, served_empty, served_status};
use serde_json::json;

#[tokio::test]
async fn the_device_reads_send_the_confirmed_paths() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_devices(),
        "/device-service/deviceregistration/devices",
        None
    );
    check!(
        server,
        gc.get_device(3_000_000_001),
        "/device-service/deviceregistration/devices/3000000001",
        None
    );
    check!(
        server,
        gc.get_device_settings(3_000_000_001),
        "/device-service/deviceservice/device-info/settings/3000000001",
        None
    );
    check!(
        server,
        gc.get_device_sync_status(3_000_000_001),
        "/device-service/deviceservice/user-device/3000000001",
        None
    );
    check!(
        server,
        gc.get_last_used_device(),
        "/device-service/deviceservice/mylastused",
        None
    );
    check!(
        server,
        gc.get_primary_training_device(),
        "/web-gateway/device-info/primary-training-device",
        None
    );
}

#[tokio::test]
async fn solar_is_read_for_a_span_and_the_end_defaults_to_today() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let start = day9().unwrap();
    check!(
        server,
        gc.get_device_solar(7, start, None),
        "/web-gateway/solar/7/2025-12-09/2025-12-10",
        None
    );
    check!(
        server,
        gc.get_device_solar(7, start, day9()),
        "/web-gateway/solar/7/2025-12-09/2025-12-09",
        None
    );
}

#[tokio::test]
async fn a_zero_device_id_is_refused_before_a_request() {
    let (server, gc) = served(json!({"ok": 1})).await;
    for (name, err) in [
        ("getDevice", gc.get_device(0).await.unwrap_err()),
        (
            "getDeviceSettings",
            gc.get_device_settings(0).await.unwrap_err(),
        ),
        (
            "getDeviceSyncStatus",
            gc.get_device_sync_status(0).await.unwrap_err(),
        ),
        (
            "getDeviceSolar",
            gc.get_device_solar(0, day9().unwrap(), None)
                .await
                .unwrap_err(),
        ),
    ] {
        assert_eq!(
            err.to_string(),
            format!("Error in {name}: Missing deviceId")
        );
    }
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn errors_name_the_method_and_an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_status(404, json!({"error": "none"})).await;
    assert_eq!(
        gc.get_devices().await.unwrap_err().to_string(),
        "Error in getDevices: ERROR: (404), Not Found, {\"error\":\"none\"}"
    );
    let (_server, gc) = served_empty().await;
    assert_eq!(gc.get_last_used_device().await.unwrap(), json!(""));
}
