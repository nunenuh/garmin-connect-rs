//! Calendar writes (extensions): schedule and unschedule a workout, move a calendar item, and
//! create, change and delete calendar events and notes. **Fake server only**: the request shapes
//! come from python-garminconnect (`docs/endpoints.md`), and no test or example sends any of them
//! to Garmin. An empty 2xx answer is the empty string.
#![cfg(feature = "unverified-writes")]

mod common;

use common::{day9, served, served_empty, served_status};
use garmin_connect::Error;
use serde_json::json;

#[tokio::test]
async fn scheduling_a_workout_posts_the_day() {
    let (server, gc) = served(json!({"ok": 1})).await;
    wrote!(
        server,
        gc.schedule_workout(123456, day9().unwrap()),
        "POST",
        "/workout-service/schedule/123456",
        None,
        r#"{"date":"2025-12-09"}"#
    );
    let w = common::last_write(&server).await;
    assert_eq!(w.content_type.as_deref(), Some("application/json"));
    wrote!(
        server,
        gc.unschedule_workout(55),
        "DELETE",
        "/workout-service/schedule/55",
        None,
        ""
    );
}

#[tokio::test]
async fn moving_a_calendar_item_puts_the_item_with_its_new_day() {
    let (server, gc) = served(json!({"ok": 1})).await;
    wrote!(
        server,
        gc.move_calendar_item(
            "workout",
            55,
            day9().unwrap(),
            Some(&json!({"title": "t", "date": "old"}))
        ),
        "PUT",
        "/calendar-service/calendarItem/workout/55/date/2025-12-09",
        None,
        r#"{"title":"t","date":"2025-12-09"}"#
    );
    wrote!(
        server,
        gc.move_calendar_item("a_b-C", 8, day9().unwrap(), None),
        "PUT",
        "/calendar-service/calendarItem/a_b-C/8/date/2025-12-09",
        None,
        r#"{"date":"2025-12-09"}"#
    );
    wrote!(
        server,
        gc.move_calendar_item("note", 8, day9().unwrap(), None),
        "PUT",
        "/calendar-service/calendarItem/note/8/date/2025-12-09",
        None,
        r#"{"date":"2025-12-09"}"#
    );
}

#[tokio::test]
async fn events_are_created_changed_and_deleted() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let event = json!({"eventName": "Race", "date": "2026-03-01", "completionTarget": {"value": 42195, "unit": "meter"}});
    wrote!(
        server,
        gc.create_calendar_event(&event),
        "POST",
        "/calendar-service/event",
        None,
        r#"{"eventName":"Race","date":"2026-03-01","completionTarget":{"value":42195,"unit":"meter"}}"#
    );
    wrote!(
        server,
        gc.update_calendar_event(9, &event),
        "PUT",
        "/calendar-service/event/9",
        None,
        r#"{"eventName":"Race","date":"2026-03-01","completionTarget":{"value":42195,"unit":"meter"}}"#
    );
    wrote!(
        server,
        gc.delete_calendar_event(9),
        "DELETE",
        "/calendar-service/event/9",
        None,
        ""
    );
}

#[tokio::test]
async fn notes_are_created_changed_and_deleted() {
    let (server, gc) = served(json!({"ok": 1})).await;
    wrote!(
        server,
        gc.create_calendar_note(day9().unwrap(), "Easy day", "legs heavy"),
        "POST",
        "/calendar-service/note",
        None,
        r#"{"noteName":"Easy day","content":"legs heavy","date":"2025-12-09"}"#
    );
    wrote!(
        server,
        gc.create_calendar_note(day9().unwrap(), "Rest", ""),
        "POST",
        "/calendar-service/note",
        None,
        r#"{"noteName":"Rest","content":"","date":"2025-12-09"}"#
    );
    wrote!(
        server,
        gc.update_calendar_note(7, day9().unwrap(), "Easy day", "better"),
        "PUT",
        "/calendar-service/note/7",
        None,
        r#"{"id":7,"noteName":"Easy day","content":"better","date":"2025-12-09"}"#
    );
    wrote!(
        server,
        gc.delete_calendar_note(7),
        "DELETE",
        "/calendar-service/note/7",
        None,
        ""
    );
}

/// Bad arguments fail before any request, naming the method.
#[tokio::test]
async fn bad_arguments_are_rejected_before_any_request() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let d = day9().unwrap();
    let cases: Vec<(&str, Error)> = vec![
        (
            "scheduleWorkout",
            gc.schedule_workout(0, d).await.unwrap_err(),
        ),
        (
            "unscheduleWorkout",
            gc.unschedule_workout(0).await.unwrap_err(),
        ),
        (
            "moveCalendarItem",
            gc.move_calendar_item("work out", 1, d, None)
                .await
                .unwrap_err(),
        ),
        (
            "moveCalendarItem",
            gc.move_calendar_item("", 1, d, None).await.unwrap_err(),
        ),
        (
            "moveCalendarItem",
            gc.move_calendar_item("workout", 0, d, None)
                .await
                .unwrap_err(),
        ),
        (
            "moveCalendarItem",
            gc.move_calendar_item("workout", 1, d, Some(&json!([1])))
                .await
                .unwrap_err(),
        ),
        (
            "createCalendarEvent",
            gc.create_calendar_event(&json!({})).await.unwrap_err(),
        ),
        (
            "createCalendarEvent",
            gc.create_calendar_event(&json!([1])).await.unwrap_err(),
        ),
        (
            "updateCalendarEvent",
            gc.update_calendar_event(0, &json!({"a": 1}))
                .await
                .unwrap_err(),
        ),
        (
            "updateCalendarEvent",
            gc.update_calendar_event(1, &json!({})).await.unwrap_err(),
        ),
        (
            "deleteCalendarEvent",
            gc.delete_calendar_event(0).await.unwrap_err(),
        ),
        (
            "createCalendarNote",
            gc.create_calendar_note(d, "  ", "c").await.unwrap_err(),
        ),
        (
            "updateCalendarNote",
            gc.update_calendar_note(0, d, "n", "c").await.unwrap_err(),
        ),
        (
            "updateCalendarNote",
            gc.update_calendar_note(1, d, "", "c").await.unwrap_err(),
        ),
        (
            "deleteCalendarNote",
            gc.delete_calendar_note(0).await.unwrap_err(),
        ),
    ];
    for (name, err) in cases {
        assert!(
            err.to_string().starts_with(&format!("Error in {name}: ")),
            "{err}"
        );
    }
    assert_eq!(
        gc.schedule_workout(0, d).await.unwrap_err().to_string(),
        "Error in scheduleWorkout: Missing workoutId"
    );
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "a bad argument sent a request"
    );
}

#[tokio::test]
async fn errors_name_the_method_and_an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    assert_eq!(
        gc.delete_calendar_note(7).await.unwrap_err().to_string(),
        "Error in deleteCalendarNote: ERROR: (500), Internal Server Error, {\"error\":\"boom\"}"
    );
    for (name, err) in [
        (
            "scheduleWorkout",
            gc.schedule_workout(1, day9().unwrap()).await.unwrap_err(),
        ),
        (
            "createCalendarEvent",
            gc.create_calendar_event(&json!({"a": 1}))
                .await
                .unwrap_err(),
        ),
        (
            "deleteCalendarEvent",
            gc.delete_calendar_event(1).await.unwrap_err(),
        ),
    ] {
        assert!(
            err.to_string().starts_with(&format!("Error in {name}: ")),
            "{err}"
        );
    }
    let (_server, gc) = served_empty().await;
    assert_eq!(gc.delete_calendar_note(7).await.unwrap(), json!(""));
    assert_eq!(gc.unschedule_workout(7).await.unwrap(), json!(""));
}
