//! Activity statistics (sum, average, min, max and count per period, up to lifetime totals)
//! and the daily resting heart rate (extensions). Garmin keeps the lifetime totals and the
//! averages in `fitnessstats-service` (the service `count_activities` already reads); every
//! lifetime or averages path guessed under `usersummary-service` answered 404.

mod common;

use common::{client_for, day9, fake_garmin, served, served_empty, served_status};
use garmin_connect::StatsAggregation;
use serde_json::json;
use wiremock::matchers::{any, path};
use wiremock::{Mock, ResponseTemplate};

#[tokio::test]
async fn stats_send_the_period_the_metrics_and_the_filters() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let start = "2025-11-01T12:00:00Z".parse().unwrap();
    check!(
        server,
        gc.get_activity_stats(
            StatsAggregation::Weekly,
            start,
            day9(),
            &["distance"],
            None,
            false
        ),
        "/fitnessstats-service/activity",
        Some("aggregation=weekly&startDate=2025-11-01&endDate=2025-12-09&metric=distance")
    );
    check!(
        server,
        gc.get_activity_stats(
            StatsAggregation::Monthly,
            start,
            None,
            &["avgHr", "duration"],
            Some("running"),
            true
        ),
        "/fitnessstats-service/activity",
        Some("aggregation=monthly&startDate=2025-11-01&endDate=2025-12-10&metric=avgHr&metric=duration&activityType=running&groupByActivityType=true")
    );
}

#[tokio::test]
async fn each_aggregation_has_its_name() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let start = day9().unwrap();
    for (aggregation, name) in [
        (StatsAggregation::Daily, "daily"),
        (StatsAggregation::Weekly, "weekly"),
        (StatsAggregation::Monthly, "monthly"),
        (StatsAggregation::Yearly, "yearly"),
        (StatsAggregation::Lifetime, "lifetime"),
    ] {
        check!(
            server,
            gc.get_activity_stats(aggregation, start, None, &["distance"], None, false),
            "/fitnessstats-service/activity",
            Some(
                format!(
                    "aggregation={name}&startDate=2025-12-09&endDate=2025-12-10&metric=distance"
                )
                .as_str()
            )
        );
    }
}

#[tokio::test]
async fn lifetime_totals_start_in_1970_and_end_today() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_lifetime_totals(&["distance", "duration"], true),
        "/fitnessstats-service/activity",
        Some("aggregation=lifetime&startDate=1970-01-01&endDate=2025-12-10&metric=distance&metric=duration&groupByActivityType=true")
    );
    check!(
        server,
        gc.get_lifetime_totals(&["calories"], false),
        "/fitnessstats-service/activity",
        Some("aggregation=lifetime&startDate=1970-01-01&endDate=2025-12-10&metric=calories")
    );
}

#[tokio::test]
async fn the_available_metrics_are_read() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_activity_stats_metrics(),
        "/fitnessstats-service/activity/availableMetrics",
        None
    );
}

#[tokio::test]
async fn a_request_without_a_metric_is_rejected_before_any_request() {
    let (server, gc) = served(json!({})).await;
    assert_eq!(
        gc.get_lifetime_totals(&[], false)
            .await
            .unwrap_err()
            .to_string(),
        "Error in getLifetimeTotals: Missing metric"
    );
    assert_eq!(
        gc.get_activity_stats(
            StatsAggregation::Daily,
            day9().unwrap(),
            None,
            &[],
            None,
            false
        )
        .await
        .unwrap_err()
        .to_string(),
        "Error in getActivityStats: Missing metric"
    );
    assert!(server.received_requests().await.unwrap().is_empty());
}

/// The resting heart rate is `metricId=60` of the user stats, keyed by the display name.
#[tokio::test]
async fn resting_heart_rate_uses_the_display_name() {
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
    let start = "2025-12-01T12:00:00Z".parse().unwrap();
    check!(
        server,
        gc.get_rhr_daily(start, day9()),
        "/userstats-service/wellness/daily/test-display",
        Some("fromDate=2025-12-01&untilDate=2025-12-09&metricId=60")
    );
    check!(
        server,
        gc.get_rhr_daily(start, None),
        "/userstats-service/wellness/daily/test-display",
        Some("fromDate=2025-12-01&untilDate=2025-12-10&metricId=60")
    );
}

#[tokio::test]
async fn errors_name_the_method() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    let want = |n: &str| {
        format!("Error in {n}: ERROR: (500), Internal Server Error, {{\"error\":\"boom\"}}")
    };
    assert_eq!(
        gc.get_lifetime_totals(&["distance"], false)
            .await
            .unwrap_err()
            .to_string(),
        want("getLifetimeTotals")
    );
    assert_eq!(
        gc.get_activity_stats_metrics()
            .await
            .unwrap_err()
            .to_string(),
        want("getActivityStatsMetrics")
    );
}

#[tokio::test]
async fn an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_empty().await;
    assert_eq!(
        gc.get_lifetime_totals(&["distance"], false).await.unwrap(),
        json!("")
    );
}
