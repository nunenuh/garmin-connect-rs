//! Calendar, training plans and courses (extensions). Paths confirmed against a real account
//! (`docs/endpoints.md`). Garmin counts months from 0 in the calendar paths; these methods take
//! 1 to 12 like a person does. Scheduled workouts are calendar items (`itemType`), so there is
//! no separate read for them; Garmin has no path for a plan by id that answered.

mod common;

use common::{served, served_empty, served_status};
use serde_json::json;

#[tokio::test]
async fn the_calendar_year_month_and_week() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_calendar_year(2026),
        "/calendar-service/year/2026",
        None
    );
    // December is month 11 on Garmin's side
    check!(
        server,
        gc.get_calendar_month(2026, 12),
        "/calendar-service/year/2026/month/11",
        None
    );
    check!(
        server,
        gc.get_calendar_month(2026, 1),
        "/calendar-service/year/2026/month/0",
        None
    );
    // the week that holds the 5th, starting on Monday (1) or Sunday (0)
    check!(
        server,
        gc.get_calendar_week(2026, 12, 5, true),
        "/calendar-service/year/2026/month/11/day/5/start/1",
        None
    );
    check!(
        server,
        gc.get_calendar_week(2026, 12, 5, false),
        "/calendar-service/year/2026/month/11/day/5/start/0",
        None
    );
}

#[tokio::test]
async fn an_impossible_date_is_refused_before_a_request() {
    let (server, gc) = served(json!({"ok": 1})).await;
    for (err, what) in [
        (
            gc.get_calendar_month(2026, 0).await.unwrap_err(),
            "Invalid month",
        ),
        (
            gc.get_calendar_month(2026, 13).await.unwrap_err(),
            "Invalid month",
        ),
        (
            gc.get_calendar_week(2026, 12, 0, true).await.unwrap_err(),
            "Invalid day",
        ),
        (
            gc.get_calendar_week(2026, 12, 32, true).await.unwrap_err(),
            "Invalid day",
        ),
        (gc.get_calendar_year(0).await.unwrap_err(), "Invalid year"),
        (
            gc.get_calendar_year(10_000).await.unwrap_err(),
            "Invalid year",
        ),
    ] {
        assert!(err.to_string().ends_with(&format!(": {what}")), "{err}");
    }
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn plans_and_courses() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_training_plans(1, 20),
        "/trainingplan-service/trainingplan/plans",
        Some("start=1&limit=20")
    );
    check!(server, gc.get_courses(), "/course-service/course", None);
    check!(
        server,
        gc.get_course(123),
        "/course-service/course/123",
        None
    );
    assert_eq!(
        gc.get_course(0).await.unwrap_err().to_string(),
        "Error in getCourse: Missing courseId"
    );
}

#[tokio::test]
async fn errors_name_the_method_and_an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    assert_eq!(
        gc.get_calendar_year(2026).await.unwrap_err().to_string(),
        "Error in getCalendarYear: ERROR: (500), Internal Server Error, {\"error\":\"boom\"}"
    );
    for (name, err) in [
        (
            "getCalendarMonth",
            gc.get_calendar_month(2026, 5).await.unwrap_err(),
        ),
        (
            "getCalendarWeek",
            gc.get_calendar_week(2026, 5, 5, true).await.unwrap_err(),
        ),
        (
            "getTrainingPlans",
            gc.get_training_plans(1, 1).await.unwrap_err(),
        ),
        ("getCourses", gc.get_courses().await.unwrap_err()),
        ("getCourse", gc.get_course(1).await.unwrap_err()),
    ] {
        assert!(
            err.to_string().starts_with(&format!("Error in {name}: ")),
            "{err}"
        );
    }
    let (_server, gc) = served_empty().await;
    assert_eq!(gc.get_courses().await.unwrap(), json!(""));
}
