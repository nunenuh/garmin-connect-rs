//! Nutrition writes (extensions): log, change and delete foods, custom foods and custom meals.
//! **Fake server only**: the shapes come from python-garminconnect (`docs/endpoints.md`); the
//! nutrition service answers 403 for the probe account, and nothing was sent to Garmin.
#![cfg(feature = "unverified-writes")]

mod common;

use chrono::NaiveTime;
use common::{client_for, day9, fake_garmin, served, served_empty, served_status};
use garmin_connect::{
    FoodLogEdit, FoodSource, GarminConnect, Locale, MealFood, NewCustomFood, QuickAdd,
};
use serde_json::{json, Value};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const US: Locale<'static> = Locale {
    region_code: "US",
    language_code: "en",
};

fn at(h: u32, m: u32, s: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(h, m, s).unwrap()
}

fn day_log() -> Value {
    json!({
        "mealDate": "2025-12-09",
        "loggedFoodsWithServingSizes": [
            {
                "logId": "L1",
                "logTimestamp": "2025-12-09T08:00:00.000Z",
                "logCategory": "REGULAR_LOG",
                "mealTime": "08:00:00",
                "mealId": 3,
                "servingQty": 2.0,
                "customMealId": null,
                "foodMetaData": {"foodId": "F9", "source": "FATSECRET", "regionCode": "US", "languageCode": "en"},
                "nutritionContent": {"servingId": "S1"}
            },
            {"logId": "Q1", "logCategory": "QUICK_ADD", "mealId": 3}
        ]
    })
}

/// A server that answers the day's food log with `day_log()` and everything else `{"ok": 1}`.
async fn with_day_log() -> (MockServer, GarminConnect) {
    let server = fake_garmin().await;
    Mock::given(method("GET"))
        .and(path("/nutrition-service/food/logs/2025-12-09"))
        .respond_with(ResponseTemplate::new(200).set_body_json(day_log()))
        .mount(&server)
        .await;
    Mock::given(wiremock::matchers::any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": 1})))
        .mount(&server)
        .await;
    let gc = client_for(&server).await;
    (server, gc)
}

#[tokio::test]
async fn a_food_is_logged_with_one_add_item() {
    let (server, gc) = served(json!({"ok": 1})).await;
    wrote!(
        server,
        gc.log_food(
            day9().unwrap(),
            3,
            " F9 ",
            "S1",
            1.5,
            FoodSource::FatSecret,
            at(8, 5, 0),
            US
        ),
        "PUT",
        "/nutrition-service/food/logs",
        None,
        r#"{"mealDate":"2025-12-09","foodLogItems":[{"logId":null,"logTimestamp":"2025-12-10T00:00:00.000Z","logSource":"GCW","logCategory":"REGULAR_LOG","mealTime":"08:05:00","action":"ADD","mealId":3,"foodId":"F9","servingId":"S1","source":"FATSECRET","regionCode":"US","languageCode":"en","servingQty":1.5,"customMealId":null}]}"#
    );
    wrote!(
        server,
        gc.log_food(
            day9().unwrap(),
            4,
            "g-1_x",
            "s2",
            2.0,
            FoodSource::Garmin,
            at(23, 59, 59),
            Locale {
                region_code: "BR",
                language_code: "pt-BR"
            }
        ),
        "PUT",
        "/nutrition-service/food/logs",
        None,
        r#"{"mealDate":"2025-12-09","foodLogItems":[{"logId":null,"logTimestamp":"2025-12-10T00:00:00.000Z","logSource":"GCW","logCategory":"REGULAR_LOG","mealTime":"23:59:59","action":"ADD","mealId":4,"foodId":"g-1_x","servingId":"s2","source":"GARMIN","regionCode":"BR","languageCode":"pt-BR","servingQty":2.0,"customMealId":null}]}"#
    );
}

#[tokio::test]
async fn a_logged_food_is_changed_keeping_what_the_edit_leaves_out() {
    let (server, gc) = with_day_log().await;
    let day = day9().unwrap();
    wrote!(
        server,
        gc.update_food_log(
            day,
            "L1",
            &FoodLogEdit {
                servings: Some(3.0),
                ..Default::default()
            }
        ),
        "PUT",
        "/nutrition-service/food/logs",
        None,
        r#"{"mealDate":"2025-12-09","foodLogItems":[{"logId":"L1","logTimestamp":"2025-12-09T08:00:00.000Z","logSource":"GCW","logCategory":"REGULAR_LOG","mealTime":"08:00:00","action":"UPDATE","mealId":3,"foodId":"F9","servingId":"S1","source":"FATSECRET","regionCode":"US","languageCode":"en","servingQty":3.0,"customMealId":null}]}"#
    );
    wrote!(
        server,
        gc.update_food_log(
            day,
            "L1",
            &FoodLogEdit {
                servings: None,
                serving_id: Some("S7"),
                meal_id: Some(5),
                meal_time: Some(at(12, 30, 0)),
            }
        ),
        "PUT",
        "/nutrition-service/food/logs",
        None,
        r#"{"mealDate":"2025-12-09","foodLogItems":[{"logId":"L1","logTimestamp":"2025-12-09T08:00:00.000Z","logSource":"GCW","logCategory":"REGULAR_LOG","mealTime":"12:30:00","action":"UPDATE","mealId":5,"foodId":"F9","servingId":"S7","source":"FATSECRET","regionCode":"US","languageCode":"en","servingQty":2.0,"customMealId":null}]}"#
    );
}

#[tokio::test]
async fn an_update_without_a_stored_serving_or_timestamp_falls_back() {
    let server = fake_garmin().await;
    let log = json!({"items": [{
        "logId": "L2",
        "servingId": "S9",
        "customMealId": 12,
        "foodMetaData": {"foodId": 77, "source": "GARMIN"}
    }]});
    Mock::given(method("GET"))
        .and(path("/nutrition-service/food/logs/2025-12-09"))
        .respond_with(ResponseTemplate::new(200).set_body_json(log))
        .mount(&server)
        .await;
    Mock::given(wiremock::matchers::any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": 1})))
        .mount(&server)
        .await;
    let gc = client_for(&server).await;
    wrote!(
        server,
        gc.update_food_log(
            day9().unwrap(),
            "L2",
            &FoodLogEdit {
                servings: Some(1.0),
                ..Default::default()
            }
        ),
        "PUT",
        "/nutrition-service/food/logs",
        None,
        r#"{"mealDate":"2025-12-09","foodLogItems":[{"logId":"L2","logTimestamp":"2025-12-10T00:00:00.000Z","logSource":"GCW","logCategory":"REGULAR_LOG","mealTime":null,"action":"UPDATE","mealId":null,"foodId":77,"servingId":"S9","source":"GARMIN","regionCode":null,"languageCode":null,"servingQty":1.0,"customMealId":12}]}"#
    );
}

#[tokio::test]
async fn an_update_refuses_what_it_cannot_change() {
    let (server, gc) = with_day_log().await;
    let day = day9().unwrap();
    let edit = FoodLogEdit {
        servings: Some(1.0),
        ..Default::default()
    };
    // a quick add has no food to resend
    let err = gc
        .update_food_log(day, "Q1", &edit)
        .await
        .unwrap_err()
        .to_string();
    assert!(
        err.starts_with("Error in updateFoodLog: log Q1 is not a logged food"),
        "{err}"
    );
    // an id that is not on the day
    assert_eq!(
        gc.update_food_log(day, "NOPE", &edit)
            .await
            .unwrap_err()
            .to_string(),
        "Error in updateFoodLog: no logged food with id(s) [NOPE] on 2025-12-09"
    );
    // nothing was written
    for r in server.received_requests().await.unwrap() {
        assert_eq!(r.method.as_str(), "GET");
    }
}

#[tokio::test]
async fn logged_foods_are_deleted_with_a_json_body() {
    let (server, gc) = with_day_log().await;
    let day = day9().unwrap();
    wrote!(
        server,
        gc.delete_food_logs(day, &["L1"]),
        "DELETE",
        "/nutrition-service/food/logs/2025-12-09",
        None,
        r#"{"logIds":["L1"]}"#
    );
    wrote!(
        server,
        gc.delete_food_logs(day, &[" L1", "Q1", "L1"]),
        "DELETE",
        "/nutrition-service/food/logs/2025-12-09",
        None,
        r#"{"logIds":["L1","Q1"]}"#
    );
    let last = server.received_requests().await.unwrap().pop().unwrap();
    assert_eq!(
        last.headers
            .get("content-type")
            .map(|v| v.to_str().unwrap().to_owned())
            .as_deref(),
        Some("application/json")
    );
    let err = gc
        .delete_food_logs(day, &["L1", "X", "Y"])
        .await
        .unwrap_err()
        .to_string();
    assert_eq!(
        err,
        "Error in deleteFoodLogs: no logged food with id(s) ['X', 'Y'] on 2025-12-09"
    );
    assert_eq!(
        server
            .received_requests()
            .await
            .unwrap()
            .last()
            .unwrap()
            .method
            .as_str(),
        "GET"
    );
}

#[tokio::test]
async fn a_quick_add_sends_calories_and_macros() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let day = day9().unwrap();
    wrote!(
        server,
        gc.quick_add_food(
            day,
            3,
            at(7, 0, 0),
            &QuickAdd {
                calories: 250,
                name: Some("  Bar "),
                carbs: Some(30.0),
                protein: Some(10.5),
                fat: None
            }
        ),
        "PUT",
        "/nutrition-service/food/logs/quickAdd",
        None,
        r#"{"mealDate":"2025-12-09","quickAddItems":[{"name":"Bar","logId":null,"logTimestamp":"2025-12-10T00:00:00.000Z","logSource":"GCW","logCategory":"QUICK_ADD","mealTime":"07:00:00","mealId":3,"action":"ADD","calories":250,"carbs":30.0,"protein":10.5,"fat":null}]}"#
    );
    // zero calories is fine when a macro is given; a blank name is no name
    wrote!(
        server,
        gc.quick_add_food(
            day,
            3,
            at(7, 0, 0),
            &QuickAdd {
                calories: 0,
                name: Some("  "),
                fat: Some(1.0),
                ..Default::default()
            }
        ),
        "PUT",
        "/nutrition-service/food/logs/quickAdd",
        None,
        r#"{"mealDate":"2025-12-09","quickAddItems":[{"name":null,"logId":null,"logTimestamp":"2025-12-10T00:00:00.000Z","logSource":"GCW","logCategory":"QUICK_ADD","mealTime":"07:00:00","mealId":3,"action":"ADD","calories":0,"carbs":null,"protein":null,"fat":1.0}]}"#
    );
}

#[tokio::test]
async fn custom_foods_are_created_changed_and_deleted() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let food = NewCustomFood {
        name: " Oats ",
        brand_name: None,
        serving_unit: "g",
        number_of_units: 40.0,
        calories: 150.0,
        nutrients: &[("carbs", 27.0), ("protein", 5.0)],
    };
    wrote!(
        server,
        gc.create_custom_food(&food, US),
        "PUT",
        "/nutrition-service/customFood",
        None,
        r#"{"foodMetaData":{"foodName":"Oats","foodType":"GENERIC","regionCode":"US","languageCode":"en"},"nutritionContents":[{"servingUnit":"g","numberOfUnits":40.0,"calories":150.0,"carbs":27.0,"protein":5.0}]}"#
    );
    let branded = NewCustomFood {
        brand_name: Some("Acme"),
        nutrients: &[],
        ..food
    };
    wrote!(
        server,
        gc.create_custom_food(&branded, US),
        "PUT",
        "/nutrition-service/customFood",
        None,
        r#"{"foodMetaData":{"foodName":"Oats","foodType":"BRAND","regionCode":"US","languageCode":"en","brandName":"Acme"},"nutritionContents":[{"servingUnit":"g","numberOfUnits":40.0,"calories":150.0}]}"#
    );
    let blank_brand = NewCustomFood {
        brand_name: Some(""),
        nutrients: &[],
        ..food
    };
    gc.create_custom_food(&blank_brand, US).await.unwrap();
    assert!(common::last_write(&server)
        .await
        .body
        .contains(r#""foodType":"GENERIC""#));
    let full = json!({"foodMetaData": {"foodId": "F1", "foodName": "Oats"}, "nutritionContents": [{"calories": 1.0}]});
    wrote!(
        server,
        gc.update_custom_food(&full),
        "PUT",
        "/nutrition-service/customFood",
        None,
        r#"{"foodMetaData":{"foodId":"F1","foodName":"Oats"},"nutritionContents":[{"calories":1.0}]}"#
    );
    wrote!(
        server,
        gc.delete_custom_food("F1"),
        "DELETE",
        "/nutrition-service/customFood/F1",
        None,
        ""
    );
}

#[tokio::test]
async fn custom_meals_are_created_changed_and_deleted() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let foods = [
        MealFood {
            food_id: "F1",
            serving_id: "S1",
            servings: 1.0,
            source: FoodSource::FatSecret,
        },
        MealFood {
            food_id: "G2",
            serving_id: "S2",
            servings: 0.5,
            source: FoodSource::Garmin,
        },
    ];
    wrote!(
        server,
        gc.create_custom_meal(" Lunch ", &foods, US),
        "PUT",
        "/nutrition-service/customMeal",
        None,
        r#"{"customMeal":{"name":"Lunch","foods":[{"foodMetaData":{"foodId":"F1","source":"FATSECRET","regionCode":"US","languageCode":"en"},"nutritionContent":{"servingId":"S1"},"servingQty":1.0},{"foodMetaData":{"foodId":"G2","source":"GARMIN","regionCode":"US","languageCode":"en"},"nutritionContent":{"servingId":"S2"},"servingQty":0.5}]}}"#
    );
    let meal = json!({"customMealId": 8, "name": "Lunch", "foods": []});
    wrote!(
        server,
        gc.update_custom_meal(&meal),
        "PUT",
        "/nutrition-service/customMeal",
        None,
        r#"{"customMeal":{"customMealId":8,"name":"Lunch","foods":[]}}"#
    );
    wrote!(
        server,
        gc.delete_custom_meal(8),
        "DELETE",
        "/nutrition-service/customMeal/8",
        None,
        ""
    );
}

#[tokio::test]
async fn bad_arguments_are_rejected_before_any_request() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let day = day9().unwrap();
    let t = at(8, 0, 0);
    let edit = FoodLogEdit {
        servings: Some(1.0),
        ..Default::default()
    };
    let food = NewCustomFood {
        name: "a",
        brand_name: None,
        serving_unit: "g",
        number_of_units: 1.0,
        calories: 1.0,
        nutrients: &[],
    };
    let one = [MealFood {
        food_id: "F1",
        serving_id: "S1",
        servings: 1.0,
        source: FoodSource::Garmin,
    }];
    let long = "x".repeat(101);
    let bad_us = |region: &'static str, language: &'static str| Locale {
        region_code: region,
        language_code: language,
    };
    let cases: Vec<(&str, String)> = vec![
        (
            "logFood",
            gc.log_food(day, 0, "F", "S", 1.0, FoodSource::Garmin, t, US)
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "logFood",
            gc.log_food(day, 1, "", "S", 1.0, FoodSource::Garmin, t, US)
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "logFood",
            gc.log_food(day, 1, "-F", "S", 1.0, FoodSource::Garmin, t, US)
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "logFood",
            gc.log_food(day, 1, &"a".repeat(65), "S", 1.0, FoodSource::Garmin, t, US)
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "logFood",
            gc.log_food(day, 1, "F", "a b", 1.0, FoodSource::Garmin, t, US)
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "logFood",
            gc.log_food(day, 1, "F", "S", 0.0, FoodSource::Garmin, t, US)
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "logFood",
            gc.log_food(day, 1, "F", "S", f64::NAN, FoodSource::Garmin, t, US)
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "logFood",
            gc.log_food(day, 1, "F", "S", -1.0, FoodSource::Garmin, t, US)
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "logFood",
            gc.log_food(
                day,
                1,
                "F",
                "S",
                1.0,
                FoodSource::Garmin,
                t,
                bad_us("us", "en"),
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "logFood",
            gc.log_food(
                day,
                1,
                "F",
                "S",
                1.0,
                FoodSource::Garmin,
                t,
                bad_us("USA", "en"),
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "logFood",
            gc.log_food(
                day,
                1,
                "F",
                "S",
                1.0,
                FoodSource::Garmin,
                t,
                bad_us("US", "EN"),
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "logFood",
            gc.log_food(
                day,
                1,
                "F",
                "S",
                1.0,
                FoodSource::Garmin,
                t,
                bad_us("US", "e"),
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "logFood",
            gc.log_food(
                day,
                1,
                "F",
                "S",
                1.0,
                FoodSource::Garmin,
                t,
                bad_us("US", "engl"),
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "logFood",
            gc.log_food(
                day,
                1,
                "F",
                "S",
                1.0,
                FoodSource::Garmin,
                t,
                bad_us("US", "en-"),
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "logFood",
            gc.log_food(
                day,
                1,
                "F",
                "S",
                1.0,
                FoodSource::Garmin,
                t,
                bad_us("US", "en-X"),
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "updateFoodLog",
            gc.update_food_log(day, "L1", &FoodLogEdit::default())
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "updateFoodLog",
            gc.update_food_log(day, "", &edit)
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "updateFoodLog",
            gc.update_food_log(
                day,
                "L1",
                &FoodLogEdit {
                    servings: Some(0.0),
                    ..Default::default()
                },
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "updateFoodLog",
            gc.update_food_log(
                day,
                "L1",
                &FoodLogEdit {
                    serving_id: Some("a b"),
                    ..Default::default()
                },
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "updateFoodLog",
            gc.update_food_log(
                day,
                "L1",
                &FoodLogEdit {
                    meal_id: Some(0),
                    ..Default::default()
                },
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "deleteFoodLogs",
            gc.delete_food_logs(day, &[]).await.unwrap_err().to_string(),
        ),
        (
            "deleteFoodLogs",
            gc.delete_food_logs(day, &[""])
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "quickAddFood",
            gc.quick_add_food(
                day,
                0,
                t,
                &QuickAdd {
                    calories: 1,
                    ..Default::default()
                },
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "quickAddFood",
            gc.quick_add_food(day, 1, t, &QuickAdd::default())
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "quickAddFood",
            gc.quick_add_food(
                day,
                1,
                t,
                &QuickAdd {
                    calories: 0,
                    carbs: Some(0.0),
                    ..Default::default()
                },
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "quickAddFood",
            gc.quick_add_food(
                day,
                1,
                t,
                &QuickAdd {
                    calories: 1,
                    name: Some(&long),
                    ..Default::default()
                },
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "quickAddFood",
            gc.quick_add_food(
                day,
                1,
                t,
                &QuickAdd {
                    calories: 1,
                    fat: Some(-1.0),
                    ..Default::default()
                },
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "createCustomFood",
            gc.create_custom_food(&NewCustomFood { name: " ", ..food }, US)
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "createCustomFood",
            gc.create_custom_food(
                &NewCustomFood {
                    name: &long,
                    ..food
                },
                US,
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "createCustomFood",
            gc.create_custom_food(
                &NewCustomFood {
                    brand_name: Some(&long),
                    ..food
                },
                US,
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "createCustomFood",
            gc.create_custom_food(
                &NewCustomFood {
                    serving_unit: &"u".repeat(51),
                    ..food
                },
                US,
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "createCustomFood",
            gc.create_custom_food(
                &NewCustomFood {
                    number_of_units: 0.0,
                    ..food
                },
                US,
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "createCustomFood",
            gc.create_custom_food(
                &NewCustomFood {
                    calories: -1.0,
                    ..food
                },
                US,
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "createCustomFood",
            gc.create_custom_food(
                &NewCustomFood {
                    nutrients: &[("zinc", 1.0)],
                    ..food
                },
                US,
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "createCustomFood",
            gc.create_custom_food(
                &NewCustomFood {
                    nutrients: &[("fat", -1.0)],
                    ..food
                },
                US,
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "createCustomFood",
            gc.create_custom_food(&food, bad_us("U", "en"))
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "updateCustomFood",
            gc.update_custom_food(&json!({}))
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "updateCustomFood",
            gc.update_custom_food(&json!({"foodMetaData": {}}))
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "updateCustomFood",
            gc.update_custom_food(&json!({"foodMetaData": {"foodId": null}}))
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "updateCustomFood",
            gc.update_custom_food(&json!({"foodMetaData": {"foodId": ""}}))
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "deleteCustomFood",
            gc.delete_custom_food(" ").await.unwrap_err().to_string(),
        ),
        (
            "deleteCustomFood",
            gc.delete_custom_food("a/b").await.unwrap_err().to_string(),
        ),
        (
            "createCustomMeal",
            gc.create_custom_meal(" ", &one, US)
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "createCustomMeal",
            gc.create_custom_meal("m", &[], US)
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "createCustomMeal",
            gc.create_custom_meal(
                "m",
                &[MealFood {
                    servings: 0.0,
                    ..one[0]
                }],
                US,
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "createCustomMeal",
            gc.create_custom_meal(
                "m",
                &[MealFood {
                    food_id: "",
                    ..one[0]
                }],
                US,
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "createCustomMeal",
            gc.create_custom_meal(
                "m",
                &[MealFood {
                    serving_id: "",
                    ..one[0]
                }],
                US,
            )
            .await
            .unwrap_err()
            .to_string(),
        ),
        (
            "createCustomMeal",
            gc.create_custom_meal("m", &one, bad_us("US", ""))
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "updateCustomMeal",
            gc.update_custom_meal(&json!({"name": "x"}))
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "updateCustomMeal",
            gc.update_custom_meal(&json!({"customMealId": null}))
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "updateCustomMeal",
            gc.update_custom_meal(&json!([1]))
                .await
                .unwrap_err()
                .to_string(),
        ),
        (
            "deleteCustomMeal",
            gc.delete_custom_meal(0).await.unwrap_err().to_string(),
        ),
    ];
    for (name, err) in cases {
        assert!(err.starts_with(&format!("Error in {name}: ")), "{err}");
    }
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "a bad argument sent a request"
    );
}

#[tokio::test]
async fn errors_name_the_method_and_an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    assert_eq!(
        gc.delete_custom_meal(1).await.unwrap_err().to_string(),
        "Error in deleteCustomMeal: ERROR: (500), Internal Server Error, {\"error\":\"boom\"}"
    );
    for (name, err) in [
        (
            "logFood",
            gc.log_food(
                day9().unwrap(),
                1,
                "F",
                "S",
                1.0,
                FoodSource::Garmin,
                at(8, 0, 0),
                US,
            )
            .await
            .unwrap_err(),
        ),
        (
            "updateFoodLog",
            gc.update_food_log(
                day9().unwrap(),
                "L1",
                &FoodLogEdit {
                    servings: Some(1.0),
                    ..Default::default()
                },
            )
            .await
            .unwrap_err(),
        ),
        (
            "deleteFoodLogs",
            gc.delete_food_logs(day9().unwrap(), &["L1"])
                .await
                .unwrap_err(),
        ),
        (
            "quickAddFood",
            gc.quick_add_food(
                day9().unwrap(),
                1,
                at(8, 0, 0),
                &QuickAdd {
                    calories: 1,
                    ..Default::default()
                },
            )
            .await
            .unwrap_err(),
        ),
        (
            "deleteCustomFood",
            gc.delete_custom_food("F1").await.unwrap_err(),
        ),
        (
            "updateCustomMeal",
            gc.update_custom_meal(&json!({"customMealId": 1}))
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
    assert_eq!(gc.delete_custom_meal(1).await.unwrap(), json!(""));
    assert_eq!(gc.delete_custom_food("F1").await.unwrap(), json!(""));
}

#[tokio::test]
async fn limits_are_inclusive_and_zero_is_allowed_where_it_makes_sense() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let day = day9().unwrap();
    let t = at(8, 0, 0);
    let name100 = "n".repeat(100);
    let food = NewCustomFood {
        name: &name100,
        brand_name: Some(&name100),
        serving_unit: &"u".repeat(50),
        number_of_units: 1.0,
        calories: 0.0,
        nutrients: &[("fat", 0.0)],
    };
    gc.create_custom_food(
        &food,
        Locale {
            region_code: "US",
            language_code: "en-abcdefgh",
        },
    )
    .await
    .unwrap();
    let w = common::last_write(&server).await;
    assert!(w.body.contains(r#""calories":0.0,"fat":0.0"#), "{}", w.body);
    assert!(w.body.contains(&format!(r#""foodName":"{name100}""#)));
    assert!(w.body.contains(r#""languageCode":"en-abcdefgh""#));
    let err = gc
        .create_custom_food(
            &food,
            Locale {
                region_code: "US",
                language_code: "en-abcdefghi",
            },
        )
        .await
        .unwrap_err();
    assert!(
        err.to_string()
            .starts_with("Error in createCustomFood: language_code"),
        "{err}"
    );
    gc.quick_add_food(
        day,
        1,
        t,
        &QuickAdd {
            calories: 1,
            name: Some(&name100),
            carbs: Some(0.0),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(common::last_write(&server)
        .await
        .body
        .contains(r#""carbs":0.0"#));
    gc.log_food(day, 1, &"a".repeat(64), "S", 1.0, FoodSource::Garmin, t, US)
        .await
        .unwrap();
}

#[tokio::test]
async fn an_update_needs_the_logged_food_to_have_a_food_id() {
    let server = fake_garmin().await;
    Mock::given(method("GET"))
        .and(path("/nutrition-service/food/logs/2025-12-09"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({"items": [{"logId": "E1", "foodMetaData": {"foodId": ""}}, {"logId": "N1", "foodMetaData": {"foodId": null}}]}),
        ))
        .mount(&server)
        .await;
    let gc = client_for(&server).await;
    let edit = FoodLogEdit {
        servings: Some(1.0),
        ..Default::default()
    };
    for id in ["E1", "N1"] {
        let err = gc
            .update_food_log(day9().unwrap(), id, &edit)
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("is not a logged food"), "{err}");
    }
}
