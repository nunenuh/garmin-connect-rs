//! Goals (extensions). Paths confirmed against a real account (`docs/endpoints.md`). The goals
//! list was empty on the probe account (so its entry shape is unknown; no typed form). Garmin
//! has no "effective goals" path (404), so there is no such read; the daily step goal is part of
//! the steps series.

mod common;

use common::{day9, served, served_empty, served_status};
use garmin_connect::{Error, GoalStatus};
use serde_json::json;

#[tokio::test]
async fn goals_are_read_by_status_and_page() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_goals(GoalStatus::Active, 1, 30),
        "/goal-service/goal/goals",
        Some("status=active&start=1&limit=30&sortOrder=asc")
    );
    check!(
        server,
        gc.get_goals(GoalStatus::Future, 31, 10),
        "/goal-service/goal/goals",
        Some("status=future&start=31&limit=10&sortOrder=asc")
    );
    check!(
        server,
        gc.get_goals(GoalStatus::Past, 1, 5),
        "/goal-service/goal/goals",
        Some("status=past&start=1&limit=5&sortOrder=asc")
    );
}

#[tokio::test]
async fn the_steps_goal_is_the_one_of_that_day() {
    let body = json!([
        {"calendarDate": "2025-12-08", "stepGoal": 7000, "totalSteps": 1},
        {"calendarDate": "2025-12-09", "stepGoal": 8000, "totalSteps": 2}
    ]);
    let (server, gc) = served(body).await;
    assert_eq!(gc.get_steps_goal(day9()).await.unwrap(), json!(8000));
    let (_, path, query) = common::last_request(&server).await;
    assert_eq!(
        path,
        "/usersummary-service/stats/steps/daily/2025-12-09/2025-12-09"
    );
    assert_eq!(query, None);
}

#[tokio::test]
async fn no_entry_for_the_day_is_null() {
    let (_server, gc) = served(json!([])).await;
    assert_eq!(gc.get_steps_goal(day9()).await.unwrap(), json!(null));
    let (_server, gc) = served(json!([{"calendarDate": "2025-12-01", "stepGoal": 5}])).await;
    assert_eq!(gc.get_steps_goal(day9()).await.unwrap(), json!(null));
    let (_server, gc) = served_empty().await;
    assert_eq!(gc.get_steps_goal(day9()).await.unwrap(), json!(null));
}

#[tokio::test]
async fn errors_name_the_method() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    assert_eq!(
        gc.get_goals(GoalStatus::Active, 1, 1)
            .await
            .unwrap_err()
            .to_string(),
        "Error in getGoals: ERROR: (500), Internal Server Error, {\"error\":\"boom\"}"
    );
    let err: Error = gc.get_steps_goal(None).await.unwrap_err();
    assert!(
        err.to_string().starts_with("Error in getStepsGoal: "),
        "{err}"
    );
}
