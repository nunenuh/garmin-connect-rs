//! The generated structs (`src/types`, from `tools/gen_types.mjs`): every declared key lands in
//! a field, unknown keys are kept, and a struct written back equals what was read.

use garmin_connect::types::*;
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Value};

fn fixtures() -> Value {
    let p = format!(
        "{}/tests/golden/typed_fixtures.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn golden_result(name: &str) -> Value {
    let p = format!("{}/tests/golden/{name}.json", env!("CARGO_MANIFEST_DIR"));
    let g: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    g["result"].clone()
}

/// Reads the synthetic response for `root`, which has every key the declaration lists, and
/// checks that none of them fell into `extra` and that writing it back changes nothing.
fn declared_keys_all_land_in_fields<T>(root: &str)
where
    T: DeserializeOwned + Serialize + UnknownFields,
{
    let fixture = fixtures()[root].clone();
    assert!(
        fixture.as_object().is_some_and(|o| !o.is_empty()),
        "{root}: empty fixture"
    );
    let typed: T =
        serde_json::from_value(fixture.clone()).unwrap_or_else(|e| panic!("{root}: {e}"));
    assert_eq!(
        typed.unknown_fields(),
        0,
        "{root}: a declared key landed in `extra`"
    );
    assert_eq!(
        serde_json::to_value(&typed).unwrap(),
        fixture,
        "{root}: round trip"
    );
}

#[test]
fn every_root_type_takes_all_its_declared_keys() {
    declared_keys_all_land_in_fields::<IUserSettings>("IUserSettings");
    declared_keys_all_land_in_fields::<ISocialProfile>("ISocialProfile");
    declared_keys_all_land_in_fields::<IWorkout>("IWorkout");
    declared_keys_all_land_in_fields::<IWorkoutDetail>("IWorkoutDetail");
    declared_keys_all_land_in_fields::<IActivity>("IActivity");
    declared_keys_all_land_in_fields::<SleepData>("SleepData");
    declared_keys_all_land_in_fields::<WeightData>("WeightData");
    declared_keys_all_land_in_fields::<UpdateWeight>("UpdateWeight");
    declared_keys_all_land_in_fields::<WaterIntake>("WaterIntake");
    declared_keys_all_land_in_fields::<GolfSummary>("GolfSummary");
    declared_keys_all_land_in_fields::<GolfScorecard>("GolfScorecard");
    declared_keys_all_land_in_fields::<HeartRate>("HeartRate");
}

/// The camel-case key reaches the snake-case field.
#[test]
fn keys_map_to_the_expected_fields() {
    let hr: HeartRate = serde_json::from_value(json!({
        "restingHeartRate": 48, "userProfilePK": 7,
        "heartRateValueDescriptors": [{"key": "timestamp", "index": 0}]
    }))
    .unwrap();
    assert_eq!(hr.resting_heart_rate.unwrap().as_u64(), Some(48));
    assert_eq!(hr.user_profile_pk.unwrap().as_u64(), Some(7));
    let descriptors = hr.heart_rate_value_descriptors.unwrap();
    assert_eq!(descriptors[0].key.as_deref(), Some("timestamp"));
    assert_eq!(descriptors[0].index.as_ref().unwrap().as_u64(), Some(0));
}

/// An unknown key is kept at the top and in a nested value, and written back.
#[test]
fn unknown_keys_are_kept_at_any_depth() {
    let mut value = fixtures()["HeartRate"].clone();
    value["zzNew"] = json!({"a": 1});
    value["heartRateValueDescriptors"][0]["zzNested"] = json!(true);
    let typed: HeartRate = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(typed.unknown_fields(), 2);
    assert_eq!(typed.extra["zzNew"], json!({"a": 1}));
    assert_eq!(serde_json::to_value(&typed).unwrap(), value);
}

/// A fixture with only some of the keys still loads; the rest are `None`.
#[test]
fn missing_keys_are_none() {
    let hr: HeartRate = serde_json::from_value(json!({"calendarDate": "2025-12-10"})).unwrap();
    assert_eq!(hr.calendar_date.as_deref(), Some("2025-12-10"));
    assert!(hr.resting_heart_rate.is_none());
    assert_eq!(hr.unknown_fields(), 0);
}

/// The one lossy point, pinned: `null` reads as absent and is not written back.
#[test]
fn null_reads_as_absent_and_is_left_out_when_written_back() {
    let w: TotalAverage = serde_json::from_value(json!({"weight": 80000, "bmi": null})).unwrap();
    assert!(w.bmi.is_none());
    assert_eq!(serde_json::to_value(&w).unwrap(), json!({"weight": 80000}));
}

/// Numbers keep what the server wrote: `82` stays whole, `80000.5` keeps its fraction.
#[test]
fn numbers_keep_their_written_form() {
    let w: TotalAverage = serde_json::from_value(json!({"weight": 80000.5, "from": 82})).unwrap();
    assert_eq!(
        serde_json::to_value(&w).unwrap(),
        json!({"weight": 80000.5, "from": 82})
    );
    // Fields are written in the declaration's order, whole numbers without a fraction.
    assert_eq!(
        serde_json::to_string(&w).unwrap(),
        r#"{"from":82,"weight":80000.5}"#
    );
}

/// The captured responses (small shapes) load and write back unchanged.
#[test]
fn captured_responses_round_trip() {
    fn rt<T: DeserializeOwned + Serialize>(name: &str) {
        let v = golden_result(name);
        let t: T = serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(serde_json::to_value(&t).unwrap(), v, "{name}");
    }
    rt::<IUserSettings>("get_user_settings");
    rt::<Vec<IActivity>>("get_activities");
    rt::<IActivity>("get_activity");
    rt::<Vec<IWorkout>>("get_workouts");
    rt::<IWorkoutDetail>("get_workout_detail");
    rt::<HeartRate>("get_heart_rate");
    rt::<SleepData>("get_sleep_data");
    rt::<WeightData>("get_daily_weight_data");
    rt::<GolfSummary>("get_golf_summary");
    rt::<GolfScorecard>("get_golf_scorecard");
    rt::<UpdateWeight>("update_weight_makassar_whole");
    rt::<WaterIntake>("update_hydration_16oz");
}

/// Garmin sends heart-rate samples as `[timestamp, bpm]` pairs (the declaration says objects;
/// found against a real account), so the field is a plain `Value` and keeps them, nulls too.
#[test]
fn heart_rate_samples_are_kept_as_sent() {
    let samples = json!([[1700000000000_i64, 60], [1700000060000_i64, null]]);
    let hr: HeartRate = serde_json::from_value(json!({"heartRateValues": samples})).unwrap();
    assert_eq!(hr.unknown_fields(), 0);
    assert_eq!(
        serde_json::to_value(&hr).unwrap(),
        json!({"heartRateValues": samples})
    );
}
