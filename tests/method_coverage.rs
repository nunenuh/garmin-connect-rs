//! Every member of the original's `GarminConnect` class has a Rust counterpart, and the
//! README table names it. The list comes from the pinned library's prototype
//! (`tools/golden/methods.cjs`), so a method the original has and this table lacks fails here.

use std::collections::BTreeMap;

/// JavaScript name -> Rust name. `constructor` is `GarminConnect::new`.
const MAP: &[(&str, &str)] = &[
    ("addRunningWorkout", "add_running_workout"),
    ("addWorkout", "add_workout"),
    ("constructor", "new"),
    ("countActivities", "count_activities"),
    ("deleteActivity", "delete_activity"),
    ("deleteWorkout", "delete_workout"),
    (
        "downloadOriginalActivityData",
        "download_original_activity_data",
    ),
    ("exportToken", "export_token"),
    ("exportTokenToFile", "export_token_to_file"),
    ("get", "get"),
    ("getActivities", "get_activities"),
    ("getActivity", "get_activity"),
    ("getDailyHydration", "get_daily_hydration"),
    ("getDailyWeightData", "get_daily_weight_data"),
    ("getDailyWeightInPounds", "get_daily_weight_in_pounds"),
    ("getGolfScorecard", "get_golf_scorecard"),
    ("getGolfSummary", "get_golf_summary"),
    ("getHeartRate", "get_heart_rate"),
    ("getSleepData", "get_sleep_data"),
    ("getSleepDuration", "get_sleep_duration"),
    ("getSteps", "get_steps"),
    ("getUserProfile", "get_user_profile"),
    ("getUserSettings", "get_user_settings"),
    ("getWorkoutDetail", "get_workout_detail"),
    ("getWorkouts", "get_workouts"),
    ("loadToken", "load_token"),
    ("loadTokenByFile", "load_token_by_file"),
    ("login", "login"),
    ("post", "post"),
    ("put", "put"),
    ("updateHydrationLogOunces", "update_hydration_log_ounces"),
    ("updateWeight", "update_weight"),
    ("uploadActivity", "upload_activity"),
];

fn read(path: &str) -> String {
    std::fs::read_to_string(format!("{}/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn every_method_of_the_original_has_a_counterpart_and_a_readme_row() {
    let original: Vec<String> = serde_json::from_str(&read("tests/golden/methods.json")).unwrap();
    let map: BTreeMap<&str, &str> = MAP.iter().copied().collect();
    let mut want: Vec<&str> = map.keys().copied().collect();
    want.sort_unstable();
    let mut have: Vec<&str> = original.iter().map(String::as_str).collect();
    have.sort_unstable();
    assert_eq!(have, want, "the original's members and this table differ");

    let source = ["src/client.rs", "src/typed_methods.rs"]
        .map(read)
        .join("\n");
    let readme = read("README.md");
    for (js, rust) in &map {
        let defined = source.contains(&format!("pub async fn {rust}("))
            || source.contains(&format!("pub fn {rust}("));
        assert!(defined, "{js}: no `fn {rust}` in the facade");
        let named = if *js == "constructor" {
            "new GarminConnect("
        } else {
            js
        };
        assert!(readme.contains(named), "{js}: not in the README table");
    }
    assert_eq!(map.len(), 33);
}
