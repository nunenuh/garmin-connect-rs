//! The typed account reads (gear, devices, records, badges, calendar, courses, menstrual
//! calendar, nutrition): each is the `Value` method read as a struct. Fixtures are synthetic
//! (`tests/golden/metrics_fixtures.json`, made by `tools/gen_shapes.mjs` from key names and kinds
//! only). Lists the probe account left empty (goals, plans, in-progress and completed
//! challenges, ad hoc history), solar, the primary training device and the single course have
//! no typed form.

mod common;

use common::{client_for, day9, fake_garmin, served};
use garmin_connect::types::UnknownFields;
use garmin_connect::{Error, GarminConnect};
use serde_json::{json, Value};
use wiremock::matchers::{any, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// A server whose profile has a display name and a profile id; everything else is `body`.
async fn served_profiled(body: Value) -> (MockServer, GarminConnect) {
    let server = fake_garmin().await;
    Mock::given(path("/userprofile-service/socialProfile"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "displayName": "test-display", "profileId": 4242
        })))
        .mount(&server)
        .await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&server)
        .await;
    let gc = client_for(&server).await;
    (server, gc)
}

fn fixture(name: &str) -> Value {
    let p = format!(
        "{}/tests/golden/metrics_fixtures.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let all: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    all[name]["body"].clone()
}

macro_rules! round_trip {
    ($body:expr, $name:expr, $gc:ident => $call:expr) => {{
        let body: Value = $body;
        assert!(!body.is_null(), "no fixture for {}", $name);
        let (_server, $gc) = served_profiled(body.clone()).await;
        let got = $call.await.unwrap_or_else(|e| panic!("{}: {e}", $name));
        assert_eq!(serde_json::to_value(&got).unwrap(), body, "{}", $name);
        assert_eq!(got.unknown_fields(), 0, "{}", $name);
    }};
    ($name:expr, $gc:ident => $call:expr) => {
        round_trip!(fixture($name), $name, $gc => $call)
    };
}

#[tokio::test]
async fn gear_reads_round_trip() {
    round_trip!("ActivityGear", gc => gc.get_gear_list_typed());
    round_trip!(fixture("ActivityGear")[0].clone(), "ActivityGear", gc => gc.get_gear_details_typed("u-1"));
    round_trip!("GearStats", gc => gc.get_gear_stats_typed("u-1"));
    round_trip!("GearActivityType", gc => gc.get_gear_defaults_typed());
    round_trip!("ActivitySummary", gc => gc.get_gear_activities_typed("u-1", 0, 5));
}

#[tokio::test]
async fn device_reads_round_trip() {
    // the list and one device share a type, so the fixture is one device
    let device = fixture("Device");
    round_trip!(json!([device.clone()]), "Device", gc => gc.get_devices_typed());
    round_trip!(device, "Device", gc => gc.get_device_typed(7));
    round_trip!("DeviceSettings", gc => gc.get_device_settings_typed(7));
    round_trip!("DeviceSyncStatus", gc => gc.get_device_sync_status_typed(7));
    round_trip!("LastUsedDevice", gc => gc.get_last_used_device_typed());
}

#[tokio::test]
async fn record_and_badge_reads_round_trip() {
    round_trip!("PersonalRecord", gc => gc.get_personal_records_typed());
    round_trip!("Badge", gc => gc.get_earned_badges_typed());
    round_trip!("Badge", gc => gc.get_available_badges_typed(true));
    round_trip!("BadgeChallenge", gc => gc.get_available_badge_challenges_typed(1, 30));
    round_trip!("BadgeChallenge", gc => gc.get_available_virtual_challenges_typed(1, 30));
}

#[tokio::test]
async fn calendar_course_menstrual_and_nutrition_reads_round_trip() {
    round_trip!("CalendarYear", gc => gc.get_calendar_year_typed(2026));
    round_trip!("CalendarMonth", gc => gc.get_calendar_month_typed(2026, 11));
    round_trip!("CalendarWeek", gc => gc.get_calendar_week_typed(2026, 12, 5, true));
    round_trip!("TrainingPlans", gc => gc.get_training_plans_typed(1, 10));
    round_trip!("Course", gc => gc.get_courses_typed());
    round_trip!(
        "MenstrualCalendar",
        gc => gc.get_menstrual_calendar_typed(day9().unwrap(), None)
    );
    round_trip!("FoodLogs", gc => gc.get_food_logs_typed(day9()));
    round_trip!("Meals", gc => gc.get_meals_typed(day9()));
}

/// A request that fails is the same error as the `Value` method gives; an answer of the wrong
/// kind is a typed error naming the type and the path.
#[tokio::test]
async fn failures_and_misfits_are_reported() {
    let (_server, gc) = common::served_status(500, json!({"error": "boom"})).await;
    let e = gc.get_devices_typed().await.unwrap_err();
    assert!(e.to_string().starts_with("Error in getDevices: "), "{e}");
    let e = gc.get_meals_typed(None).await.unwrap_err();
    assert!(e.to_string().starts_with("Error in getMeals: "), "{e}");

    let (_server, gc) = served(json!({"meals": "not a list"})).await;
    match gc.get_meals_typed(None).await.unwrap_err() {
        Error::Typed { ty, path, .. } => {
            assert_eq!(ty, "Meals");
            assert_eq!(path, "meals");
        }
        other => panic!("{other}"),
    }
}

/// The typed method sends the request its `Value` method sends.
#[tokio::test]
async fn typed_reads_send_the_same_requests() {
    let (server, gc) = served(json!({})).await;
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
    sends!(
        gc.get_gear_stats_typed("u-1"),
        "/gear-service/gear/stats/u-1"
    );
    sends!(
        gc.get_device_typed(7),
        "/device-service/deviceregistration/devices/7"
    );
    sends!(gc.get_earned_badges_typed(), "/badge-service/badge/earned");
    sends!(
        gc.get_calendar_month_typed(2026, 11),
        "/calendar-service/year/2026/month/10"
    );
    sends!(
        gc.get_food_logs_typed(day9()),
        "/nutrition-service/food/logs/2025-12-09"
    );
    sends!(
        gc.get_menstrual_calendar_typed(day9().unwrap(), None),
        "/periodichealth-service/menstrualcycle/calendar/2025-12-09/2025-12-10"
    );
    let end: chrono::DateTime<chrono::Utc> = "2025-12-12T12:00:00Z".parse().unwrap();
    sends!(
        gc.get_menstrual_calendar_typed(day9().unwrap(), Some(end)),
        "/periodichealth-service/menstrualcycle/calendar/2025-12-09/2025-12-12"
    );
}
