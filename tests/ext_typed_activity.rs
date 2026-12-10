//! The typed activity reads: each is the `Value` method read as a struct. Fixtures are
//! synthetic (`tests/golden/metrics_fixtures.json`, made by `tools/gen_shapes.mjs` from key
//! names and kinds only).

mod common;

use common::{client_for, fake_garmin, served};
use garmin_connect::types::UnknownFields;
use garmin_connect::{ActivityFilters, Error};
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
async fn detail_reads_round_trip() {
    round_trip!("ActivityDetails", gc => gc.get_activity_details_typed(55, None, None));
    round_trip!("ActivityLaps", gc => gc.get_activity_splits_typed(55));
    round_trip!("ActivityLaps", gc => gc.get_activity_laps_typed(55));
    round_trip!("ActivityTypedSplits", gc => gc.get_activity_typed_splits_typed(55));
    round_trip!("ActivitySplitSummaries", gc => gc.get_activity_split_summaries_typed(55));
    round_trip!("ActivityWeather", gc => gc.get_activity_weather_typed(55));
    round_trip!("ActivityZoneTime", gc => gc.get_activity_hr_in_zones_typed(55));
    round_trip!("ActivityZoneTime", gc => gc.get_activity_power_in_zones_typed(55));
    round_trip!("ActivityExerciseSets", gc => gc.get_activity_exercise_sets_typed(55));
    round_trip!("ActivityGear", gc => gc.get_activity_gear_typed(55));
    round_trip!("ActivityType", gc => gc.get_activity_types_typed());
    round_trip!("ActivityEventType", gc => gc.get_activity_event_types_typed());
}

#[tokio::test]
async fn the_adjacent_activities_are_two_answers() {
    let (_server, gc) = served(json!({"activityId": 7})).await;
    let got = gc.get_adjacent_activities_typed(55).await.unwrap();
    assert_eq!(got.previous.unwrap().activity_id.unwrap().as_u64(), Some(7));
    assert_eq!(got.next.unwrap().activity_id.unwrap().as_u64(), Some(7));
    let (_server, gc) = served(json!({"activityId": null})).await;
    let got = gc.get_adjacent_activities_typed(55).await.unwrap();
    assert!(got.next.unwrap().activity_id.is_none());
}

#[tokio::test]
async fn the_polyline_is_the_track_or_none() {
    let body = fixture("ActivityDetails");
    let (_server, gc) = served(body.clone()).await;
    let got = gc.get_activity_polyline_typed(55, Some(10)).await.unwrap();
    assert_eq!(serde_json::to_value(&got).unwrap(), body["geoPolylineDTO"]);
    let (_server, gc) = served(json!({"geoPolylineDTO": null})).await;
    assert!(gc
        .get_activity_polyline_typed(55, None)
        .await
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn search_returns_activity_summaries() {
    round_trip!("ActivitySummary", gc => gc.search_activities_typed(0, 5, &ActivityFilters::default()));
}

#[tokio::test]
async fn the_records_of_an_activity_are_typed() {
    let mut record = fixture("PersonalRecord")[0].clone();
    record["activityId"] = json!(55);
    let server = fake_garmin().await;
    Mock::given(path("/userprofile-service/socialProfile"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"displayName": "test-display"})),
        )
        .mount(&server)
        .await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([record.clone()])))
        .mount(&server)
        .await;
    let gc = client_for(&server).await;
    let got = gc
        .get_personal_records_for_activity_typed(55)
        .await
        .unwrap();
    assert_eq!(serde_json::to_value(&got).unwrap(), json!([record]));
    assert_eq!(got.unknown_fields(), 0);
}

/// A key the shape does not know is kept and counted; a field of the wrong kind names its path.
#[tokio::test]
async fn unknown_keys_are_kept_and_a_wrong_kind_names_the_path() {
    let mut body = fixture("ActivityWeather");
    body["aBrandNewKey"] = json!(1);
    let (_server, gc) = served(body.clone()).await;
    let got = gc.get_activity_weather_typed(55).await.unwrap();
    assert_eq!(got.unknown_fields(), 1);
    assert_eq!(serde_json::to_value(&got).unwrap(), body);

    let mut body = fixture("ActivityLaps");
    body["lapDTOs"][0]["distance"] = json!("far");
    let (_server, gc) = served(body).await;
    let err = gc.get_activity_laps_typed(55).await.unwrap_err();
    assert!(matches!(err, Error::Typed { .. }), "{err}");
    assert!(
        err.to_string()
            .starts_with("The response is not a ActivityLaps: lapDTOs[0].distance: "),
        "{err}"
    );
}

/// Each typed method sends the request its `Value` method sends (the answer is ignored).
#[tokio::test]
async fn typed_reads_send_the_same_requests() {
    let (server, gc) = served(json!({})).await;
    macro_rules! sends {
        ($call:expr, $path:expr) => {{
            let _ = $call.await;
            let got = common::last_request(&server).await.1;
            assert_eq!(got, $path, "{}", stringify!($call));
        }};
    }
    let id = "/activity-service/activity/55";
    sends!(
        gc.get_activity_details_typed(55, None, None),
        format!("{id}/details")
    );
    sends!(
        gc.get_activity_polyline_typed(55, None),
        format!("{id}/details")
    );
    sends!(gc.get_activity_splits_typed(55), format!("{id}/splits"));
    sends!(
        gc.get_activity_typed_splits_typed(55),
        format!("{id}/typedsplits")
    );
    sends!(gc.get_activity_laps_typed(55), format!("{id}/laps"));
    sends!(
        gc.get_activity_split_summaries_typed(55),
        format!("{id}/split_summaries")
    );
    sends!(
        gc.get_activity_hr_in_zones_typed(55),
        format!("{id}/hrTimeInZones")
    );
    sends!(
        gc.get_activity_power_in_zones_typed(55),
        format!("{id}/powerTimeInZones")
    );
    sends!(gc.get_activity_weather_typed(55), format!("{id}/weather"));
    sends!(
        gc.get_activity_exercise_sets_typed(55),
        format!("{id}/exerciseSets")
    );
    sends!(
        gc.get_activity_gear_typed(55),
        "/gear-service/gear/filterGear".to_string()
    );
    sends!(
        gc.get_activity_types_typed(),
        "/activity-service/activity/activityTypes".to_string()
    );
    sends!(
        gc.get_activity_event_types_typed(),
        "/activity-service/activity/eventTypes".to_string()
    );
    sends!(
        gc.search_activities_typed(0, 1, &ActivityFilters::default()),
        "/activitylist-service/activities/search/activities".to_string()
    );
    sends!(gc.get_adjacent_activities_typed(55), format!("{id}/next"));
}
