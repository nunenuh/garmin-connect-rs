//! Menstrual and pregnancy data (extensions). Paths confirmed against a real account
//! (`docs/endpoints.md`). Where there is nothing logged Garmin answers 200 with an empty body,
//! which is the empty string here. They are not typed: the probe account had nothing in the
//! day, summary and pregnancy answers, and the calendar's lists were not worth guessing.

mod common;

use common::{day9, served, served_empty, served_status};
use serde_json::json;

#[tokio::test]
async fn the_menstrual_reads_send_the_confirmed_paths() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_menstrual_day(day9()),
        "/periodichealth-service/menstrualcycle/dayview/2025-12-09",
        None
    );
    check!(
        server,
        gc.get_menstrual_day(None),
        "/periodichealth-service/menstrualcycle/dayview/2025-12-10",
        None
    );
    check!(
        server,
        gc.get_menstrual_summary(day9()),
        "/periodichealth-service/menstrualcycle/summary/2025-12-09",
        None
    );
    check!(
        server,
        gc.get_menstrual_calendar(day9().unwrap(), None),
        "/periodichealth-service/menstrualcycle/calendar/2025-12-09/2025-12-10",
        None
    );
    check!(
        server,
        gc.get_menstrual_calendar(day9().unwrap(), day9()),
        "/periodichealth-service/menstrualcycle/calendar/2025-12-09/2025-12-09",
        None
    );
    check!(
        server,
        gc.get_pregnancy_snapshot(),
        "/periodichealth-service/menstrualcycle/pregnancysnapshot",
        None
    );
}

#[tokio::test]
async fn errors_name_the_method_and_nothing_logged_is_an_empty_string() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    assert_eq!(
        gc.get_pregnancy_snapshot().await.unwrap_err().to_string(),
        "Error in getPregnancySnapshot: ERROR: (500), Internal Server Error, {\"error\":\"boom\"}"
    );
    for (name, err) in [
        (
            "getMenstrualDay",
            gc.get_menstrual_day(None).await.unwrap_err(),
        ),
        (
            "getMenstrualSummary",
            gc.get_menstrual_summary(None).await.unwrap_err(),
        ),
        (
            "getMenstrualCalendar",
            gc.get_menstrual_calendar(day9().unwrap(), None)
                .await
                .unwrap_err(),
        ),
    ] {
        assert!(
            err.to_string().starts_with(&format!("Error in {name}: ")),
            "{err}"
        );
    }
    let (_server, gc) = served_empty().await;
    assert_eq!(gc.get_menstrual_day(None).await.unwrap(), json!(""));
    assert_eq!(gc.get_pregnancy_snapshot().await.unwrap(), json!(""));
}
