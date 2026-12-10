//! The typed wellness reads: each is the `Value` method read as a struct. Fixtures are
//! synthetic (`tests/golden/metrics_fixtures.json`, made by `tools/gen_shapes.mjs` from key
//! names and kinds only). `get_naps` and `get_activity_stats_metrics` have no typed form.

mod common;

use chrono::{DateTime, Utc};
use common::{client_for, day9, fake_garmin, served};
use garmin_connect::types::UnknownFields;
use garmin_connect::GarminConnect;
use garmin_connect::{DailyStat, Error, StatsAggregation, WeeklyStat};
use serde_json::{json, Value};
use wiremock::matchers::{any, path};
use wiremock::MockServer;
use wiremock::{Mock, ResponseTemplate};

fn fixture(name: &str) -> Value {
    let p = format!(
        "{}/tests/golden/metrics_fixtures.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let all: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    all[name]["body"].clone()
}

/// A server that answers the profile with a display name and everything else with `body`.
async fn served_named(body: Value) -> (MockServer, GarminConnect) {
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

macro_rules! round_trip {
    ($name:expr, $gc:ident => $call:expr) => {
        round_trip!($name, served, $gc => $call)
    };
    ($name:expr, $serve:ident, $gc:ident => $call:expr) => {{
        let body = fixture($name);
        assert!(!body.is_null(), "no fixture for {}", $name);
        let (_server, $gc) = $serve(body.clone()).await;
        let got = $call.await.unwrap_or_else(|e| panic!("{}: {e}", $name));
        assert_eq!(serde_json::to_value(&got).unwrap(), body, "{}", $name);
        assert_eq!(got.unknown_fields(), 0, "{}", $name);
    }};
}

#[tokio::test]
async fn daily_reads_round_trip() {
    let s = day9().unwrap();
    round_trip!("UserSummary", served_named, gc => gc.get_user_summary_typed(day9()));
    round_trip!("FloorsData", gc => gc.get_floors_typed(day9()));
    round_trip!("MovementInterval", served_named, gc => gc.get_daily_movement_typed(day9()));
    round_trip!("DailyStatEntry", gc => gc.get_daily_stats_typed(DailyStat::Steps, s, None));
    round_trip!("WeeklyStatEntry", gc => gc.get_weekly_stats_typed(WeeklyStat::Steps, None, 4));
    round_trip!("WeeklyStatEntry", gc => gc.get_weekly_intensity_minutes_typed(s, None));
    round_trip!("WeeklyStatEntry", gc => gc.get_monthly_steps_typed(None, 3));
    round_trip!("SleepStats", gc => gc.get_sleep_stats_typed(s, None));
    round_trip!("RhrDaily", served_named, gc => gc.get_rhr_daily_typed(s, None));
}

#[tokio::test]
async fn weight_and_stats_reads_round_trip() {
    let s = day9().unwrap();
    round_trip!("WeighIns", gc => gc.get_weigh_ins_typed(s, None));
    round_trip!("BodyComposition", gc => gc.get_body_composition_typed(s, None));
    round_trip!("LatestWeight", gc => gc.get_latest_weight_typed(None));
    round_trip!("BloodPressure", gc => gc.get_blood_pressure_typed(s, None));
    round_trip!("ActivityStatsEntry", gc => gc.get_lifetime_totals_typed(&["distance"], true));
    round_trip!(
        "ActivityStatsEntry",
        gc => gc.get_activity_stats_typed(StatsAggregation::Weekly, s, None, &["distance"], None, false)
    );
}

/// The scores are picked out of the stats, then read as `SleepScore`s.
#[tokio::test]
async fn the_sleep_scores_are_typed() {
    let body = json!({"individualStats": [
        {"calendarDate": "2025-12-08", "values": {"sleepScore": 81, "sleepScoreQuality": "GOOD"}}
    ]});
    let (_server, gc) = served(body).await;
    let got = gc
        .get_sleep_scores_typed(day9().unwrap(), None)
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(&got).unwrap(),
        json!([{"calendarDate": "2025-12-08", "sleepScore": 81, "sleepScoreQuality": "GOOD"}])
    );
    assert_eq!(got.unknown_fields(), 0);
}

/// The typed method sends the request its `Value` method sends (the answer is ignored).
#[tokio::test]
async fn typed_reads_send_the_same_requests() {
    let server = fake_garmin().await;
    Mock::given(path("/userprofile-service/socialProfile"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"displayName": "test-display"})),
        )
        .mount(&server)
        .await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .mount(&server)
        .await;
    let gc = client_for(&server).await;
    macro_rules! sends {
        ($call:expr, $path:expr) => {{
            let _ = $call.await;
            let (_, path, query) = common::last_request(&server).await;
            let got = match query {
                Some(q) => format!("{path}?{q}"),
                None => path,
            };
            assert_eq!(got, $path, "{}", stringify!($call));
        }};
    }
    let s = day9().unwrap();
    let e: DateTime<Utc> = "2025-12-12T12:00:00Z".parse().unwrap();
    sends!(
        gc.get_user_summary_typed(day9()),
        "/usersummary-service/usersummary/daily/test-display?calendarDate=2025-12-09"
    );
    sends!(
        gc.get_floors_typed(day9()),
        "/wellness-service/wellness/floorsChartData/daily/2025-12-09"
    );
    sends!(
        gc.get_daily_movement_typed(day9()),
        "/wellness-service/wellness/dailySummaryChart/test-display?date=2025-12-09"
    );
    sends!(
        gc.get_daily_stats_typed(DailyStat::Floors, s, Some(e)),
        "/usersummary-service/stats/floors/daily/2025-12-09/2025-12-12"
    );
    sends!(
        gc.get_weekly_stats_typed(WeeklyStat::Calories, Some(e), 4),
        "/usersummary-service/stats/calories/weekly/2025-12-12/4"
    );
    sends!(
        gc.get_weekly_intensity_minutes_typed(s, Some(e)),
        "/usersummary-service/stats/im/weekly/2025-12-09/2025-12-12"
    );
    sends!(
        gc.get_monthly_steps_typed(Some(e), 3),
        "/usersummary-service/stats/steps/monthly/2025-12-12/3"
    );
    sends!(
        gc.get_sleep_stats_typed(s, Some(e)),
        "/sleep-service/stats/sleep/daily/2025-12-09/2025-12-12"
    );
    sends!(
        gc.get_sleep_scores_typed(s, Some(e)),
        "/sleep-service/stats/sleep/daily/2025-12-09/2025-12-12"
    );
    sends!(
        gc.get_weigh_ins_typed(s, Some(e)),
        "/weight-service/weight/dateRange?startDate=2025-12-09&endDate=2025-12-12"
    );
    sends!(
        gc.get_body_composition_typed(s, Some(e)),
        "/weight-service/weight/range/2025-12-09/2025-12-12?includeAll=true"
    );
    sends!(
        gc.get_latest_weight_typed(day9()),
        "/weight-service/weight/latest?date=2025-12-09"
    );
    sends!(
        gc.get_blood_pressure_typed(s, Some(e)),
        "/bloodpressure-service/bloodpressure/range/2025-12-09/2025-12-12?includeAll=true"
    );
    sends!(
        gc.get_activity_stats_typed(StatsAggregation::Daily, s, Some(e), &["distance"], None, false),
        "/fitnessstats-service/activity?aggregation=daily&startDate=2025-12-09&endDate=2025-12-12&metric=distance"
    );
    sends!(
        gc.get_lifetime_totals_typed(&["distance"], false),
        "/fitnessstats-service/activity?aggregation=lifetime&startDate=1970-01-01&endDate=2025-12-10&metric=distance"
    );
    sends!(
        gc.get_rhr_daily_typed(s, Some(e)),
        "/userstats-service/wellness/daily/test-display?fromDate=2025-12-09&untilDate=2025-12-12&metricId=60"
    );
}

#[tokio::test]
async fn unknown_keys_are_kept_and_a_wrong_kind_names_the_path() {
    let mut body = fixture("LatestWeight");
    body["aBrandNewKey"] = json!(1);
    let (_server, gc) = served(body.clone()).await;
    let got = gc.get_latest_weight_typed(day9()).await.unwrap();
    assert_eq!(got.unknown_fields(), 1);
    assert_eq!(serde_json::to_value(&got).unwrap(), body);

    let mut body = fixture("LatestWeight");
    body["weight"] = json!("heavy");
    let (_server, gc) = served(body).await;
    let err = gc.get_latest_weight_typed(day9()).await.unwrap_err();
    assert!(matches!(err, Error::Typed { .. }), "{err}");
    assert!(
        err.to_string()
            .starts_with("The response is not a LatestWeight: weight: "),
        "{err}"
    );
}
