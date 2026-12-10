//! Training readiness, training status and load balance (extensions). Paths confirmed in
//! `docs/endpoints.md`.

mod common;

use common::{day9, served, served_status};
use serde_json::json;

#[tokio::test]
async fn training_reads_send_the_confirmed_requests() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_training_readiness(day9()),
        "/metrics-service/metrics/trainingreadiness/2025-12-09",
        None
    );
    check!(
        server,
        gc.get_training_status(day9()),
        "/metrics-service/metrics/trainingstatus/aggregated/2025-12-09",
        None
    );
    check!(
        server,
        gc.get_daily_training_status(day9()),
        "/metrics-service/metrics/trainingstatus/daily/2025-12-09",
        None
    );
    check!(
        server,
        gc.get_training_load_balance(None),
        "/metrics-service/metrics/trainingloadbalance/latest/2025-12-10",
        None
    );
}

#[tokio::test]
async fn errors_name_the_method() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    let cases = [
        (
            "getTrainingReadiness",
            gc.get_training_readiness(None).await,
        ),
        ("getTrainingStatus", gc.get_training_status(None).await),
        (
            "getDailyTrainingStatus",
            gc.get_daily_training_status(None).await,
        ),
        (
            "getTrainingLoadBalance",
            gc.get_training_load_balance(None).await,
        ),
    ];
    for (name, got) in cases {
        assert_eq!(
            got.unwrap_err().to_string(),
            format!("Error in {name}: ERROR: (500), Internal Server Error, {{\"error\":\"boom\"}}")
        );
    }
}
