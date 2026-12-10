//! Nutrition reads (extensions). Paths confirmed against a real account (`docs/endpoints.md`).
//! Food search answers 403 and the recent, favorites, range and summary paths answer 404, so
//! there is nothing to wrap for them. Not typed: the settings answer was empty on the probe
//! account and the log and meal objects are food-specific.

mod common;

use common::{day9, served, served_empty, served_status};
use serde_json::json;

#[tokio::test]
async fn the_nutrition_reads_send_the_confirmed_paths() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_food_logs(day9()),
        "/nutrition-service/food/logs/2025-12-09",
        None
    );
    check!(
        server,
        gc.get_food_logs(None),
        "/nutrition-service/food/logs/2025-12-10",
        None
    );
    check!(
        server,
        gc.get_nutrition_settings(day9()),
        "/nutrition-service/settings/2025-12-09",
        None
    );
    check!(
        server,
        gc.get_nutrition_settings(None),
        "/nutrition-service/settings/2025-12-10",
        None
    );
    check!(
        server,
        gc.get_meals(day9()),
        "/nutrition-service/meals/2025-12-09",
        None
    );
    check!(
        server,
        gc.get_meals(None),
        "/nutrition-service/meals/2025-12-10",
        None
    );
}

#[tokio::test]
async fn errors_name_the_method_and_nothing_logged_is_an_empty_string() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    assert_eq!(
        gc.get_meals(None).await.unwrap_err().to_string(),
        "Error in getMeals: ERROR: (500), Internal Server Error, {\"error\":\"boom\"}"
    );
    for (name, err) in [
        ("getFoodLogs", gc.get_food_logs(None).await.unwrap_err()),
        (
            "getNutritionSettings",
            gc.get_nutrition_settings(None).await.unwrap_err(),
        ),
    ] {
        assert!(
            err.to_string().starts_with(&format!("Error in {name}: ")),
            "{err}"
        );
    }
    let (_server, gc) = served_empty().await;
    assert_eq!(gc.get_nutrition_settings(None).await.unwrap(), json!(""));
}
