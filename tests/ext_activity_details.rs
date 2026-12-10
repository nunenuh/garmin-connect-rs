//! Activity details and the GPS polyline (extensions). The polyline has no path of its own:
//! it is `geoPolylineDTO` in the details (`docs/endpoints.md`).

mod common;

use common::{served, served_empty, served_status};
use serde_json::json;

#[tokio::test]
async fn details_send_only_the_sizes_given() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_activity_details(55, None, None),
        "/activity-service/activity/55/details",
        None
    );
    check!(
        server,
        gc.get_activity_details(55, Some(200), None),
        "/activity-service/activity/55/details",
        Some("maxChartSize=200")
    );
    check!(
        server,
        gc.get_activity_details(55, Some(200), Some(100)),
        "/activity-service/activity/55/details",
        Some("maxChartSize=200&maxPolylineSize=100")
    );
}

#[tokio::test]
async fn the_polyline_is_read_from_the_details_with_a_small_chart() {
    let poly =
        json!({"startPoint": {"lat": 1.5, "lon": 2.5}, "polyline": [{"lat": 1.5, "lon": 2.5}]});
    let (server, gc) =
        served(json!({"geoPolylineDTO": poly, "activityDetailMetrics": [1, 2]})).await;
    let got = gc.get_activity_polyline(55, Some(500)).await.unwrap();
    assert_eq!(got, poly);
    let (method, path, query) = common::last_request(&server).await;
    assert_eq!(method, "GET");
    assert_eq!(path, "/activity-service/activity/55/details");
    assert_eq!(query.as_deref(), Some("maxChartSize=1&maxPolylineSize=500"));
    gc.get_activity_polyline(55, None).await.unwrap();
    let (_, _, query) = common::last_request(&server).await;
    assert_eq!(query.as_deref(), Some("maxChartSize=1"));
}

/// An activity without GPS (a treadmill run) has a `null` polyline; that is the answer.
#[tokio::test]
async fn an_activity_without_gps_has_a_null_polyline() {
    let (_server, gc) = served(json!({"geoPolylineDTO": null, "activityDetailMetrics": []})).await;
    assert_eq!(
        gc.get_activity_polyline(55, None).await.unwrap(),
        json!(null)
    );
    let (_server, gc) = served(json!({"activityDetailMetrics": []})).await;
    assert_eq!(
        gc.get_activity_polyline(55, None).await.unwrap(),
        json!(null)
    );
}

#[tokio::test]
async fn an_activity_id_of_zero_is_rejected_before_any_request() {
    let (server, gc) = served(json!({})).await;
    assert_eq!(
        gc.get_activity_details(0, None, None)
            .await
            .unwrap_err()
            .to_string(),
        "Error in getActivityDetails: Missing activityId"
    );
    assert_eq!(
        gc.get_activity_polyline(0, None)
            .await
            .unwrap_err()
            .to_string(),
        "Error in getActivityPolyline: Missing activityId"
    );
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn errors_name_the_method() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    let want = |n: &str| {
        format!("Error in {n}: ERROR: (500), Internal Server Error, {{\"error\":\"boom\"}}")
    };
    assert_eq!(
        gc.get_activity_details(5, None, None)
            .await
            .unwrap_err()
            .to_string(),
        want("getActivityDetails")
    );
    assert_eq!(
        gc.get_activity_polyline(5, None)
            .await
            .unwrap_err()
            .to_string(),
        want("getActivityPolyline")
    );
}

#[tokio::test]
async fn an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_empty().await;
    assert_eq!(
        gc.get_activity_details(5, None, None).await.unwrap(),
        json!("")
    );
    assert_eq!(gc.get_activity_polyline(5, None).await.unwrap(), json!(""));
}
