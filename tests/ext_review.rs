//! Arguments and names the pre-1.0 review found unchecked: page positions, calendar days,
//! a manual activity's zone and start, a profile name in a path, and the type named in a
//! `*_typed` error.

mod common;

use common::{client_for, fake_garmin, served};
use garmin_connect::{ActivityFilters, Error, GarminConnect};
use serde_json::json;
use wiremock::matchers::{any, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn with_profile(display_name: &str) -> (MockServer, GarminConnect) {
    let server = fake_garmin().await;
    Mock::given(path("/userprofile-service/socialProfile"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({ "displayName": display_name })),
        )
        .mount(&server)
        .await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": 1})))
        .mount(&server)
        .await;
    let gc = client_for(&server).await;
    (server, gc)
}

async fn paths(server: &MockServer) -> Vec<String> {
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| r.url.path().to_owned())
        .collect()
}

#[tokio::test]
async fn a_negative_page_is_refused_before_a_request_is_made() {
    let (server, gc) = with_profile("u").await;
    let none = ActivityFilters::new();
    for err in [
        gc.search_activities(-1, 10, &none).await.unwrap_err(),
        gc.search_activities(0, -1, &none).await.unwrap_err(),
        gc.get_gear_activities("abcd", -5, 10).await.unwrap_err(),
        gc.get_goals(garmin_connect::GoalStatus::Active, -1, 10)
            .await
            .unwrap_err(),
        gc.get_training_plans(0, -1).await.unwrap_err(),
        gc.get_available_badge_challenges(-1, 10).await.unwrap_err(),
    ] {
        assert!(err.to_string().contains("must not be negative"), "{err}");
    }
    assert_eq!(paths(&server).await, Vec::<String>::new());
    gc.search_activities(0, 10, &none).await.unwrap();
}

#[tokio::test]
async fn a_day_that_is_not_in_the_month_is_refused() {
    let (_server, gc) = with_profile("u").await;
    let err = gc.get_calendar_week(2026, 2, 31, true).await.unwrap_err();
    assert_eq!(
        err.to_string(),
        "Error in getCalendarWeek: year, month and day are not a date"
    );
    gc.get_calendar_week(2028, 2, 29, true).await.unwrap();
}

#[tokio::test]
async fn a_manual_activity_needs_a_real_zone_start_and_duration() {
    let (server, gc) = with_profile("u").await;
    let bad = [
        ("2026-12-01T10:00:00.000", "Not/AZone", 30, "time zone"),
        ("yesterday", "Europe/Paris", 30, "start_datetime"),
        ("2026-12-01T10:00:00.000", "Europe/Paris", 0, "duration_min"),
    ];
    for (start, zone, minutes, word) in bad {
        let err = gc
            .create_manual_activity(start, zone, "running", 5.0, minutes, "x")
            .await
            .unwrap_err();
        assert!(
            err.to_string()
                .to_lowercase()
                .contains(&word.to_lowercase()),
            "{word}: {err}"
        );
    }
    assert_eq!(paths(&server).await, Vec::<String>::new());
    gc.create_manual_activity(
        "2026-12-01T10:00:00.000",
        "Europe/Paris",
        "running",
        5.0,
        30,
        "x",
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn a_profile_name_is_encoded_in_the_path() {
    let (server, gc) = with_profile("a b/c?d#e").await;
    gc.get_personal_records().await.unwrap();
    let got = paths(&server).await;
    let prs = got.iter().find(|p| p.contains("/prs/")).unwrap();
    assert_eq!(
        prs,
        "/personalrecord-service/personalrecord/prs/a%20b%2Fc%3Fd%23e"
    );
}

#[tokio::test]
async fn a_typed_list_error_names_the_item_type_without_stray_marks() {
    let (_server, gc) = served(json!("not a list")).await;
    match gc.get_activity_types_typed().await.unwrap_err() {
        Error::Typed { ty, .. } => assert_eq!(ty, "Vec<ActivityType>"),
        other => panic!("{other}"),
    }
}
