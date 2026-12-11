//! Respiration, `SpO2` and health status (extensions). Paths confirmed in `docs/endpoints.md`.

mod common;

use common::{day9, served, served_status};
use serde_json::json;

#[tokio::test]
async fn respiration_spo2_and_health_status_send_the_confirmed_requests() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_respiration_data(day9()),
        "/wellness-service/wellness/daily/respiration/2025-12-09",
        None
    );
    check!(
        server,
        gc.get_spo2_data(day9()),
        "/wellness-service/wellness/daily/spo2/2025-12-09",
        None
    );
    check!(
        server,
        gc.get_health_status(day9()),
        "/healthstatus-service/healthstatus/summary/2025-12-09",
        None
    );
    check!(
        server,
        gc.get_health_status(None),
        "/healthstatus-service/healthstatus/summary/2025-12-10",
        None
    );
}

#[tokio::test]
async fn errors_name_the_method() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    let cases = [
        ("getRespirationData", gc.get_respiration_data(None).await),
        ("getSpo2Data", gc.get_spo2_data(None).await),
        ("getHealthStatus", gc.get_health_status(None).await),
    ];
    for (name, got) in cases {
        assert_eq!(
            got.unwrap_err().to_string(),
            format!("Error in {name}: ERROR: (500), Internal Server Error, {{\"error\":\"boom\"}}")
        );
    }
}
