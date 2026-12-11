//! The public facade, ported from `dist/garmin/GarminConnect.js` (garmin-connect 1.6.2),
//! exercised the way vert's `backend/src/infra/garmin/garmin.ts` uses the original.

mod common;

use chrono::FixedOffset;
use garmin_connect::clock::Clock;
use garmin_connect::{Credentials, GarminConnect};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

struct FixedClock;
impl Clock for FixedClock {
    fn nonce(&self) -> String {
        "nonceABCDEFGHIJKLMNOPQRSTUVWXYZ0".into()
    }
    fn timestamp(&self) -> u64 {
        1765324800
    }
    fn now_ms(&self) -> i64 {
        1765324800000
    }
    fn offset_at(&self, _ms: i64) -> FixedOffset {
        FixedOffset::east_opt(0).unwrap()
    }
}

fn golden(name: &str) -> Value {
    let p = format!("{}/tests/golden/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

async fn fake_garmin() -> MockServer {
    let s = common::fake_garmin().await;
    let html = |b: &str| ResponseTemplate::new(200).set_body_raw(b.to_owned(), "text/html");
    Mock::given(path("/oauth_consumer.json"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"consumer_key": "CK", "consumer_secret": "CS"})),
        )
        .mount(&s)
        .await;
    Mock::given(path("/sso/embed"))
        .respond_with(html("<html>embed</html>"))
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path("/sso/signin"))
        .respond_with(html(
            r#"<input type="hidden" name="_csrf" value="CSRF123" />"#,
        ))
        .mount(&s)
        .await;
    Mock::given(method("POST"))
        .and(path("/sso/signin"))
        .respond_with(html(r#"embed?ticket=ST-TICKET-1""#))
        .mount(&s)
        .await;
    Mock::given(path("/oauth-service/oauth/preauthorized"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_raw("oauth_token=OT1&oauth_token_secret=OS1", "text/plain"),
        )
        .mount(&s)
        .await;
    Mock::given(path("/oauth-service/oauth/exchange/user/2.0"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "scope": "x", "jti": "j", "access_token": "AT1", "token_type": "Bearer",
            "refresh_token": "RT1", "expires_in": 3600, "refresh_token_expires_in": 7200
        })))
        .mount(&s)
        .await;
    Mock::given(path("/userprofile-service/socialProfile"))
        .and(header("authorization", "Bearer AT1"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"displayName": "test-display", "profileId": 42})),
        )
        .mount(&s)
        .await;
    s
}

fn gc(server: &MockServer) -> GarminConnect {
    GarminConnect::builder(Credentials::new(
        "test-user@example.com",
        "test-pass word&+",
    ))
    .base_urls(
        &server.uri(),
        &server.uri(),
        "https://connect.garmin.com/modern",
    )
    .oauth_consumer_url(&format!("{}/oauth_consumer.json", server.uri()))
    .clock(Arc::new(FixedClock))
    .build()
    .unwrap()
}

#[tokio::test]
async fn login_gives_the_same_tokens_as_the_original() {
    let server = fake_garmin().await;
    let gc = gc(&server);
    gc.login().await.unwrap();
    let (o1, o2) = gc.export_token().await.unwrap();
    let g = golden("login_ok");
    assert_eq!(serde_json::to_value(&o1).unwrap(), g["result"]["oauth1"]);
    assert_eq!(
        serde_json::to_string(&o2).unwrap(),
        serde_json::to_string(&g["result"]["oauth2"]).unwrap()
    );
}

#[tokio::test]
async fn vert_flow_load_files_then_profile_then_write_back() {
    let server = fake_garmin().await;
    let gc = gc(&server);
    let dir = tempfile::tempdir().unwrap();
    let golden_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/export_token_files");
    for f in ["oauth1_token.json", "oauth2_token.json"] {
        std::fs::copy(golden_dir.join(f), dir.path().join(f)).unwrap();
    }
    gc.load_token_by_file(dir.path()).await.unwrap();
    let profile = gc.get_user_profile().await.unwrap();
    assert_eq!(profile, golden("get_profile")["result"]);
    let reqs = server.received_requests().await.unwrap();
    let g = golden("get_profile");
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].url.path(), g["requests"][0]["path"]);
    gc.export_token_to_file(dir.path()).await.unwrap();
    for f in ["oauth1_token.json", "oauth2_token.json"] {
        assert_eq!(
            std::fs::read_to_string(dir.path().join(f)).unwrap(),
            std::fs::read_to_string(golden_dir.join(f)).unwrap(),
            "{f}"
        );
    }
}

#[tokio::test]
async fn export_token_without_login_has_the_original_error() {
    let server = fake_garmin().await;
    let err = gc(&server).export_token().await.unwrap_err();
    assert_eq!(err.to_string(), "exportToken: Token not found");
}

#[tokio::test]
async fn login_with_replaces_the_stored_credentials_like_the_original() {
    let server = fake_garmin().await;
    let mut gc = gc(&server);
    gc.login_with("other@example.com", "pw").await.unwrap();
    let post = server
        .received_requests()
        .await
        .unwrap()
        .into_iter()
        .find(|r| r.method.as_str() == "POST" && r.url.path() == "/sso/signin")
        .unwrap();
    assert!(String::from_utf8_lossy(&post.body).contains("other@example.com"));
    assert_eq!(gc.credentials().username, "other@example.com");
}

#[tokio::test]
async fn login_with_empty_arguments_keeps_the_stored_credentials_like_the_original() {
    let server = fake_garmin().await;
    let mut gc = gc(&server);
    gc.login_with("", "pw").await.unwrap();
    assert_eq!(gc.credentials().username, "test-user@example.com");
    assert_eq!(gc.credentials().password, "test-pass word&+");
}

#[test]
fn the_client_and_its_futures_can_cross_threads() {
    fn is_send<T: Send>(_: &T) {}
    fn is_send_sync<T: Send + Sync>() {}
    is_send_sync::<GarminConnect>();
    let gc = GarminConnect::new(Credentials::new("u", "p"), "garmin.com").unwrap();
    let dir = Path::new("x");
    is_send(&gc.login());
    is_send(&gc.get_user_profile());
    is_send(&gc.get_user_settings());
    is_send(&gc.get_activities(Some(0), Some(20), None, None));
    is_send(&gc.get_activity(1));
    is_send(&gc.count_activities());
    is_send(&gc.get("u"));
    is_send(&gc.post("u", None));
    is_send(&gc.put("u", None));
    is_send(&gc.delete("u"));
    is_send(&gc.get_workouts(None, None));
    is_send(&gc.get_workout_detail("1"));
    is_send(&gc.delete_workout("1"));
    is_send(&gc.get_steps(None));
    is_send(&gc.get_heart_rate(None));
    is_send(&gc.get_sleep_data(None));
    is_send(&gc.get_sleep_duration(None));
    is_send(&gc.get_daily_weight_data(None));
    is_send(&gc.get_daily_weight_in_pounds(None));
    is_send(&gc.update_weight(None, 150.0, "UTC"));
    is_send(&gc.get_daily_hydration(None));
    is_send(&gc.update_hydration_log_ounces(None, 16.0));
    is_send(&gc.get_golf_summary());
    is_send(&gc.get_golf_scorecard(1));
    is_send(&gc.get_hrv_data(None));
    is_send(&gc.get_stress_data(None));
    is_send(&gc.get_body_battery(None, None));
    is_send(&gc.get_body_battery_events(None));
    is_send(&gc.get_respiration_data(None));
    is_send(&gc.get_spo2_data(None));
    is_send(&gc.get_health_status(None));
    is_send(&gc.get_training_readiness(None));
    is_send(&gc.get_training_status(None));
    is_send(&gc.get_daily_training_status(None));
    is_send(&gc.get_training_load_balance(None));
    let d = chrono::Utc::now();
    let mut challenge: garmin_connect::MfaChallenge =
        serde_json::from_value(json!({"csrf": "c", "cookies": [], "referer": "r"})).unwrap();
    is_send(&gc.get_max_metrics(d, None));
    is_send(&gc.get_max_metrics_latest(None));
    is_send(&gc.get_race_predictions());
    is_send(&gc.get_endurance_score(d, None));
    is_send(&gc.get_hill_score(d, None));
    is_send(&gc.get_fitness_age(None));
    is_send(&gc.get_heart_rate_zones());
    is_send(&gc.get_power_zones());
    is_send(&gc.get_cycling_ftp());
    is_send(&gc.get_lactate_threshold());
    is_send(&gc.get_critical_swim_speed(None));
    is_send(&gc.search_activities(0, 1, &garmin_connect::ActivityFilters::default()));
    is_send(&gc.get_adjacent_activities(1));
    is_send(&gc.get_activity_details(1, None, None));
    is_send(&gc.get_activity_polyline(1, None));
    is_send(&gc.get_activity_splits(1));
    is_send(&gc.get_activity_typed_splits(1));
    is_send(&gc.get_activity_laps(1));
    is_send(&gc.get_activity_split_summaries(1));
    is_send(&gc.get_activity_hr_in_zones(1));
    is_send(&gc.get_activity_power_in_zones(1));
    is_send(&gc.get_activity_weather(1));
    is_send(&gc.get_activity_gear(1));
    is_send(&gc.get_activity_exercise_sets(1));
    is_send(&gc.get_personal_records_for_activity(1));
    is_send(&gc.get_activity_types());
    is_send(&gc.get_activity_event_types());
    is_send(&gc.get_user_summary(None));
    is_send(&gc.get_floors(None));
    is_send(&gc.get_daily_movement(None));
    is_send(&gc.get_daily_stats(garmin_connect::DailyStat::Steps, d, None));
    is_send(&gc.get_weekly_stats(garmin_connect::WeeklyStat::Steps, None, 4));
    is_send(&gc.get_weekly_intensity_minutes(d, None));
    is_send(&gc.get_monthly_steps(None, 3));
    is_send(&gc.get_sleep_stats(d, None));
    is_send(&gc.get_sleep_scores(d, None));
    is_send(&gc.get_naps(None));
    is_send(&gc.get_weigh_ins(d, None));
    is_send(&gc.get_body_composition(d, None));
    is_send(&gc.get_latest_weight(None));
    is_send(&gc.get_blood_pressure(d, None));
    is_send(&gc.get_lifetime_totals(&["distance"], false));
    is_send(&gc.get_activity_stats(
        garmin_connect::StatsAggregation::Daily,
        d,
        None,
        &["distance"],
        None,
        false,
    ));
    is_send(&gc.get_activity_stats_metrics());
    is_send(&gc.get_rhr_daily(d, None));
    is_send(&gc.get_user_summary_typed(None));
    is_send(&gc.get_floors_typed(None));
    is_send(&gc.get_daily_movement_typed(None));
    is_send(&gc.get_daily_stats_typed(garmin_connect::DailyStat::Steps, d, None));
    is_send(&gc.get_weekly_stats_typed(garmin_connect::WeeklyStat::Steps, None, 4));
    is_send(&gc.get_weekly_intensity_minutes_typed(d, None));
    is_send(&gc.get_monthly_steps_typed(None, 3));
    is_send(&gc.get_sleep_stats_typed(d, None));
    is_send(&gc.get_sleep_scores_typed(d, None));
    is_send(&gc.get_weigh_ins_typed(d, None));
    is_send(&gc.get_body_composition_typed(d, None));
    is_send(&gc.get_latest_weight_typed(None));
    is_send(&gc.get_blood_pressure_typed(d, None));
    is_send(&gc.get_lifetime_totals_typed(&["distance"], false));
    is_send(&gc.get_activity_stats_typed(
        garmin_connect::StatsAggregation::Daily,
        d,
        None,
        &["distance"],
        None,
        false,
    ));
    is_send(&gc.get_rhr_daily_typed(d, None));
    is_send(&gc.search_activities_typed(0, 1, &garmin_connect::ActivityFilters::default()));
    is_send(&gc.get_adjacent_activities_typed(1));
    is_send(&gc.get_activity_details_typed(1, None, None));
    is_send(&gc.get_activity_polyline_typed(1, None));
    is_send(&gc.get_activity_splits_typed(1));
    is_send(&gc.get_activity_typed_splits_typed(1));
    is_send(&gc.get_activity_laps_typed(1));
    is_send(&gc.get_activity_split_summaries_typed(1));
    is_send(&gc.get_activity_hr_in_zones_typed(1));
    is_send(&gc.get_activity_power_in_zones_typed(1));
    is_send(&gc.get_activity_weather_typed(1));
    is_send(&gc.get_activity_gear_typed(1));
    is_send(&gc.get_activity_exercise_sets_typed(1));
    is_send(&gc.get_personal_records_for_activity_typed(1));
    is_send(&gc.get_activity_types_typed());
    is_send(&gc.get_activity_event_types_typed());
    is_send(&gc.get_body_battery_typed(None, None));
    is_send(&gc.get_hrv_data_typed(None));
    is_send(&gc.get_stress_data_typed(None));
    is_send(&gc.get_body_battery_events_typed(None));
    is_send(&gc.get_respiration_data_typed(None));
    is_send(&gc.get_spo2_data_typed(None));
    is_send(&gc.get_health_status_typed(None));
    is_send(&gc.get_training_readiness_typed(None));
    is_send(&gc.get_training_status_typed(None));
    is_send(&gc.get_daily_training_status_typed(None));
    is_send(&gc.get_training_load_balance_typed(None));
    is_send(&gc.get_max_metrics_latest_typed(None));
    is_send(&gc.get_fitness_age_typed(None));
    is_send(&gc.get_race_predictions_typed());
    is_send(&gc.get_endurance_score_typed(d, None));
    is_send(&gc.get_hill_score_typed(d, None));
    is_send(&gc.get_heart_rate_zones_typed());
    is_send(&gc.get_power_zones_typed());
    is_send(&gc.get_cycling_ftp_typed());
    is_send(&gc.get_lactate_threshold_typed());
    is_send(&gc.add_running_workout("n", 1.0, "d"));
    is_send(&gc.add_workout(&garmin_connect::Workout::Detail(serde_json::Map::default())));
    is_send(&gc.get_with_query("u", &[("a", Some("1"))]));
    is_send(&gc.get_bytes("u"));
    let part =
        garmin_connect::http::FilePart::new("userfile", "a.fit", "application/octet-stream", b"x");
    is_send(&gc.post_multipart("u", &part));
    is_send(&gc.get_gear_list());
    is_send(&gc.get_gear_defaults());
    is_send(&gc.get_gear_details("u"));
    is_send(&gc.get_gear_stats("u"));
    is_send(&gc.get_gear_activities("u", 0, 5));
    is_send(&gc.get_devices());
    is_send(&gc.get_device(1));
    is_send(&gc.get_device_settings(1));
    is_send(&gc.get_device_sync_status(1));
    is_send(&gc.get_last_used_device());
    is_send(&gc.get_primary_training_device());
    is_send(&gc.get_device_solar(1, d, None));
    is_send(&gc.get_personal_records());
    is_send(&gc.get_earned_badges());
    is_send(&gc.get_available_badges(true));
    is_send(&gc.get_available_badge_challenges(1, 5));
    is_send(&gc.get_in_progress_badge_challenges(1, 5));
    is_send(&gc.get_completed_badge_challenges(1, 5));
    is_send(&gc.get_available_virtual_challenges(1, 5));
    is_send(&gc.get_in_progress_virtual_challenges(1, 5));
    is_send(&gc.get_ad_hoc_challenge_history());
    is_send(&gc.get_goals(garmin_connect::GoalStatus::Active, 1, 5));
    is_send(&gc.get_steps_goal(None));
    is_send(&gc.get_calendar_year(2026));
    is_send(&gc.get_calendar_month(2026, 1));
    is_send(&gc.get_calendar_week(2026, 1, 1, true));
    is_send(&gc.get_training_plans(1, 5));
    is_send(&gc.get_courses());
    is_send(&gc.get_course(1));
    is_send(&gc.get_menstrual_day(None));
    is_send(&gc.get_menstrual_summary(None));
    is_send(&gc.get_menstrual_calendar(d, None));
    is_send(&gc.get_pregnancy_snapshot());
    is_send(&gc.get_food_logs(None));
    is_send(&gc.get_nutrition_settings(None));
    is_send(&gc.get_meals(None));
    is_send(&gc.get_gear_list_typed());
    is_send(&gc.get_gear_details_typed("u"));
    is_send(&gc.get_gear_stats_typed("u"));
    is_send(&gc.get_gear_defaults_typed());
    is_send(&gc.get_gear_activities_typed("u", 0, 5));
    is_send(&gc.get_devices_typed());
    is_send(&gc.get_device_typed(1));
    is_send(&gc.get_device_settings_typed(1));
    is_send(&gc.get_device_sync_status_typed(1));
    is_send(&gc.get_last_used_device_typed());
    is_send(&gc.get_personal_records_typed());
    is_send(&gc.get_earned_badges_typed());
    is_send(&gc.get_available_badges_typed(true));
    is_send(&gc.get_available_badge_challenges_typed(1, 30));
    is_send(&gc.get_available_virtual_challenges_typed(1, 30));
    is_send(&gc.get_calendar_year_typed(2026));
    is_send(&gc.get_calendar_month_typed(2026, 1));
    is_send(&gc.get_calendar_week_typed(2026, 1, 1, true));
    is_send(&gc.get_training_plans_typed(1, 10));
    is_send(&gc.get_courses_typed());
    is_send(&gc.get_menstrual_calendar_typed(d, None));
    is_send(&gc.get_food_logs_typed(None));
    is_send(&gc.get_meals_typed(None));
    is_send(&gc.get_gear_list_v2(0, 20));
    is_send(&gc.get_gear_details_v2("u"));
    is_send(&gc.get_course_favorites());
    is_send(&gc.convert_activity_to_course(1));
    is_send(&gc.start_login());
    is_send(&gc.resume_login(&mut challenge, "123456"));
    is_send(&gc.upload_activity(Path::new("u.fit"), Some("fit")));
    is_send(&gc.upload_activity(Path::new("u.fit"), None));
    is_send(&gc.load_token_by_file(dir));
    is_send(&gc.export_token_to_file(dir));
    is_send(&gc.export_token());
}

#[test]
fn the_writes_and_their_futures_can_cross_threads() {
    fn is_send<T: Send>(_: &T) {}
    let gc = GarminConnect::new(Credentials::new("u", "p"), "garmin.com").unwrap();
    let d = chrono::Utc::now();
    let note_day = d;
    is_send(&gc.schedule_workout(1, note_day));
    is_send(&gc.unschedule_workout(1));
    is_send(&gc.move_calendar_item("workout", 1, note_day, None));
    is_send(&gc.create_calendar_event(&serde_json::json!({"a": 1})));
    is_send(&gc.update_calendar_event(1, &serde_json::json!({"a": 1})));
    is_send(&gc.delete_calendar_event(1));
    is_send(&gc.create_calendar_note(note_day, "n", "c"));
    is_send(&gc.update_calendar_note(1, note_day, "n", "c"));
    is_send(&gc.delete_calendar_note(1));
    is_send(&gc.update_activity(1, &serde_json::json!({"a": 1})));
    is_send(&gc.set_activity_name(1, "n"));
    is_send(&gc.set_activity_description(1, "d"));
    is_send(&gc.set_activity_type(1, 1, "k", 1));
    is_send(&gc.set_activity_favorite(1, true));
    is_send(&gc.create_manual_activity_from_json(&serde_json::json!({"a": 1})));
    is_send(&gc.create_manual_activity("s", "UTC", "running", 1.0, 1, "n"));
    is_send(&gc.upload_activity_image(1, std::path::Path::new("p.jpg")));
    is_send(&gc.delete_activity_image(1, "i"));
    is_send(&gc.create_gear(&garmin_connect::NewGear::new(
        "SHOES", "b", "m", "n", note_day,
    )));
    is_send(&gc.update_gear("u", &garmin_connect::GearEdit::default()));
    is_send(&gc.set_gear_status("u", garmin_connect::GearStatus::Active));
    is_send(&gc.delete_gear("u"));
    is_send(&gc.add_gear_to_activity("u", 1));
    is_send(&gc.remove_gear_from_activity("u", 1));
    is_send(&gc.add_weigh_in(70.0, garmin_connect::WeightUnit::Kilograms, None, "UTC"));
    is_send(&gc.delete_weigh_in(1, note_day, "UTC"));
    is_send(&gc.set_blood_pressure(120, 80, None, None, "UTC", ""));
    is_send(&gc.update_blood_pressure(&serde_json::json!({"version": 1}), "n"));
    is_send(&gc.delete_blood_pressure(1, note_day, "UTC"));
    is_send(&gc.set_sleep_note(note_day, "n"));
    is_send(&gc.delete_sleep_note(note_day));
    is_send(&gc.add_nap(note_day, note_day, "UTC"));
    is_send(&gc.set_nap_window(note_day, note_day, note_day, note_day, "UTC"));
    is_send(&gc.delete_nap(note_day, note_day, "UTC"));
    is_send(&gc.set_steps_goal(Some(1), None));
    is_send(&gc.update_heart_rate_zones(&[]));
    is_send(&gc.update_power_zones(&[]));
    is_send(&gc.create_course(&serde_json::json!({})));
    is_send(&gc.update_course(1, &serde_json::json!({})));
    is_send(&gc.delete_course(1));
    is_send(&gc.set_course_favorite(1, true));
    is_send(&gc.import_course(Path::new("c.gpx")));
    is_send(&gc.update_device_settings(1, &serde_json::json!({})));
    is_send(&gc.set_primary_training_device(1));
    is_send(&gc.set_primary_activity_tracker(1));
    is_send(&gc.send_scheduled_workouts_to_devices());
}

/// The writes that have not been confirmed against a real account (behind the feature).
#[cfg(feature = "unverified-writes")]
#[test]
fn the_unverified_writes_and_their_futures_can_cross_threads() {
    fn is_send<T: Send>(_: &T) {}
    let gc = GarminConnect::new(Credentials::new("u", "p"), "garmin.com").unwrap();
    let note_day = chrono::Utc::now();
    is_send(&gc.set_gear_default("RUNNING", "u", true));
    is_send(&gc.set_sleep_window(note_day, note_day, "UTC"));
    is_send(&gc.create_sleep_window(note_day, note_day, "UTC"));
    is_send(&gc.set_daily_goal("HYDRATION", 1.0, None));
    let loc = garmin_connect::Locale {
        region_code: "US",
        language_code: "en",
    };
    let noon = chrono::NaiveTime::from_hms_opt(12, 0, 0).unwrap();
    is_send(&gc.log_food(
        note_day,
        1,
        "F",
        "S",
        1.0,
        garmin_connect::FoodSource::Garmin,
        noon,
        loc,
    ));
    is_send(&gc.update_food_log(note_day, "L", &garmin_connect::FoodLogEdit::default()));
    is_send(&gc.delete_food_logs(note_day, &["L"]));
    is_send(&gc.quick_add_food(note_day, 1, noon, &garmin_connect::QuickAdd::default()));
    let food = garmin_connect::NewCustomFood {
        name: "n",
        brand_name: None,
        serving_unit: "g",
        number_of_units: 1.0,
        calories: 1.0,
        nutrients: &[],
    };
    is_send(&gc.create_custom_food(&food, loc));
    is_send(&gc.update_custom_food(&serde_json::json!({})));
    is_send(&gc.delete_custom_food("F"));
    is_send(&gc.create_custom_meal("m", &[], loc));
    is_send(&gc.update_custom_meal(&serde_json::json!({})));
    is_send(&gc.delete_custom_meal(1));
}

#[test]
fn default_domain_and_timeouts() {
    let gc = GarminConnect::new(Credentials::new("u", "p"), "garmin.com").unwrap();
    assert_eq!(gc.urls().signin_url(), "https://sso.garmin.com/sso/signin");
    assert_eq!(gc.request_timeout(), std::time::Duration::from_secs(45));
    assert_eq!(gc.refresh_deadline(), std::time::Duration::from_secs(90));
}

#[test]
fn debug_output_never_shows_the_password() {
    let c = Credentials::new("u@example.com", "s3cret");
    assert!(!format!("{c:?}").contains("s3cret"));
}

#[tokio::test]
async fn the_request_options_are_on_the_facade() {
    let server = fake_garmin().await;
    Mock::given(path("/q"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": 1})))
        .mount(&server)
        .await;
    Mock::given(path("/bin"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(vec![0u8, 255], "application/zip"))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/up"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"up": 1})))
        .mount(&server)
        .await;
    let gc = gc(&server);
    gc.login().await.unwrap();
    let base = server.uri();
    let q = gc
        .get_with_query(&format!("{base}/q"), &[("a", Some("b c")), ("n", None)])
        .await
        .unwrap();
    assert_eq!(q, json!({"ok": 1}));
    assert_eq!(
        gc.get_bytes(&format!("{base}/bin")).await.unwrap(),
        vec![0u8, 255]
    );
    let part =
        garmin_connect::http::FilePart::new("userfile", "a.fit", "application/octet-stream", b"x");
    assert_eq!(
        gc.post_multipart(&format!("{base}/up"), &part)
            .await
            .unwrap(),
        json!({"up": 1})
    );
    let reqs = server.received_requests().await.unwrap();
    let q = reqs.iter().find(|r| r.url.path() == "/q").unwrap();
    assert_eq!(q.url.query(), Some("a=b+c"));
    assert!(reqs
        .iter()
        .filter(|r| ["/q", "/bin", "/up"].contains(&r.url.path()))
        .all(|r| r.headers.get("authorization").unwrap() == "Bearer AT1"));
}
