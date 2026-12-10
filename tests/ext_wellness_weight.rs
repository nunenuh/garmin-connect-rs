//! Weigh-ins over a range, body composition, the latest weight and blood pressure
//! (extensions). Paths confirmed in `docs/endpoints.md`.

mod common;

use common::{day9, served, served_empty, served_status};
use serde_json::json;

#[tokio::test]
async fn each_read_sends_its_confirmed_request() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let start = "2025-12-01T12:00:00Z".parse().unwrap();
    check!(
        server,
        gc.get_weigh_ins(start, day9()),
        "/weight-service/weight/dateRange",
        Some("startDate=2025-12-01&endDate=2025-12-09")
    );
    check!(
        server,
        gc.get_weigh_ins(start, None),
        "/weight-service/weight/dateRange",
        Some("startDate=2025-12-01&endDate=2025-12-10")
    );
    check!(
        server,
        gc.get_body_composition(start, day9()),
        "/weight-service/weight/range/2025-12-01/2025-12-09",
        Some("includeAll=true")
    );
    check!(
        server,
        gc.get_latest_weight(day9()),
        "/weight-service/weight/latest",
        Some("date=2025-12-09")
    );
    check!(
        server,
        gc.get_latest_weight(None),
        "/weight-service/weight/latest",
        Some("date=2025-12-10")
    );
    check!(
        server,
        gc.get_blood_pressure(start, day9()),
        "/bloodpressure-service/bloodpressure/range/2025-12-01/2025-12-09",
        Some("includeAll=true")
    );
    check!(
        server,
        gc.get_blood_pressure(start, None),
        "/bloodpressure-service/bloodpressure/range/2025-12-01/2025-12-10",
        Some("includeAll=true")
    );
}

#[tokio::test]
async fn errors_name_the_method() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    let s = day9().unwrap();
    let want = |n: &str| {
        format!("Error in {n}: ERROR: (500), Internal Server Error, {{\"error\":\"boom\"}}")
    };
    assert_eq!(
        gc.get_weigh_ins(s, None).await.unwrap_err().to_string(),
        want("getWeighIns")
    );
    assert_eq!(
        gc.get_body_composition(s, None)
            .await
            .unwrap_err()
            .to_string(),
        want("getBodyComposition")
    );
    assert_eq!(
        gc.get_latest_weight(None).await.unwrap_err().to_string(),
        want("getLatestWeight")
    );
    assert_eq!(
        gc.get_blood_pressure(s, None)
            .await
            .unwrap_err()
            .to_string(),
        want("getBloodPressure")
    );
}

#[tokio::test]
async fn an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_empty().await;
    assert_eq!(gc.get_latest_weight(None).await.unwrap(), json!(""));
    assert_eq!(
        gc.get_blood_pressure(day9().unwrap(), None).await.unwrap(),
        json!("")
    );
}
