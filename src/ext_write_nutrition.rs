//! Nutrition writes: log, change and delete foods on a day, and make custom foods and meals.
//! **Not confirmed against a real account**: the nutrition service answers 403 to every write on
//! the probe account (it has no nutrition access), so the requests follow python-garminconnect
//! (see `docs/endpoints.md`) and nothing more. The day's food log, which the logged-food edit
//! and delete read first, answered 200.
//!
//! Unlike python-garminconnect, a region and language are always passed in (it fills a missing
//! one from the nutrition settings, an extra hidden read), and a time of day is always passed
//! in (it defaults to now in the profile's zone).

use crate::client::GarminConnect;
use crate::error::Result;
use crate::ext_args::{checked_id, checked_object, invalid};
use crate::ext_write::Verb;
use chrono::{DateTime, NaiveTime, Utc};
use serde_json::{json, Map, Value};

const LOG_SOURCE: &str = "GCW";
const NUTRIENTS: [&str; 18] = [
    "carbs",
    "protein",
    "fat",
    "fiber",
    "sugar",
    "addedSugars",
    "saturatedFat",
    "monounsaturatedFat",
    "polyunsaturatedFat",
    "transFat",
    "cholesterol",
    "sodium",
    "potassium",
    "vitaminA",
    "vitaminC",
    "vitaminD",
    "calcium",
    "iron",
];

/// Where a logged food comes from: Garmin's own database (custom foods) or `FatSecret`'s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoodSource {
    /// A food in `FatSecret`'s database (the default of the app's search).
    FatSecret,
    /// A food in Garmin's own database, such as a custom food.
    Garmin,
}

impl FoodSource {
    const fn key(self) -> &'static str {
        match self {
            Self::FatSecret => "FATSECRET",
            Self::Garmin => "GARMIN",
        }
    }
}

/// The region and language of a food database, such as `US` and `en`.
#[derive(Debug, Clone, Copy)]
pub struct Locale<'a> {
    /// Two upper-case letters.
    pub region_code: &'a str,
    /// Two or three lower-case letters, then optional `-` parts.
    pub language_code: &'a str,
}

/// A change to a logged food: set the fields you want changed and leave the rest `None`.
#[derive(Debug, Clone, Copy, Default)]
pub struct FoodLogEdit<'a> {
    /// How many servings.
    pub servings: Option<f64>,
    /// Another serving of the same food.
    pub serving_id: Option<&'a str>,
    /// Another meal of the day.
    pub meal_id: Option<u64>,
    /// Another time of day.
    pub meal_time: Option<NaiveTime>,
}

/// Calories and optional macros (grams) logged without picking a food.
#[derive(Debug, Clone, Copy, Default)]
pub struct QuickAdd<'a> {
    /// Calories; may be 0 when a macro is given.
    pub calories: u32,
    /// A label, at most 100 characters.
    pub name: Option<&'a str>,
    /// Grams of carbohydrate.
    pub carbs: Option<f64>,
    /// Grams of protein.
    pub protein: Option<f64>,
    /// Grams of fat.
    pub fat: Option<f64>,
}

/// A custom food with one serving.
#[derive(Debug, Clone, Copy)]
pub struct NewCustomFood<'a> {
    /// The name, at most 100 characters.
    pub name: &'a str,
    /// A brand; makes the food a brand food.
    pub brand_name: Option<&'a str>,
    /// A unit name such as `g`, at most 50 characters.
    pub serving_unit: &'a str,
    /// How many of the unit one serving is.
    pub number_of_units: f64,
    /// Calories of one serving.
    pub calories: f64,
    /// Amounts by key (`carbs`, `protein`, `fat`, `fiber`, `sugar`, `addedSugars`,
    /// `saturatedFat`, `monounsaturatedFat`, `polyunsaturatedFat`, `transFat`, `cholesterol`,
    /// `sodium`, `potassium`, `vitaminA`, `vitaminC`, `vitaminD`, `calcium`, `iron`).
    pub nutrients: &'a [(&'a str, f64)],
}

/// One food of a custom meal.
#[derive(Debug, Clone, Copy)]
pub struct MealFood<'a> {
    /// The food's id.
    pub food_id: &'a str,
    /// The serving's id.
    pub serving_id: &'a str,
    /// How many servings.
    pub servings: f64,
    /// Which database the food is in.
    pub source: FoodSource,
}

fn plain_id(method: &'static str, what: &str, value: &str) -> Result<String> {
    let text = value.trim();
    let mut chars = text.chars();
    let ok = chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && chars.clone().count() < 64
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if ok {
        Ok(text.to_owned())
    } else {
        Err(invalid(method, &format!("{what} must be a plain id")))
    }
}

fn amount(method: &'static str, what: &str, value: f64, allow_zero: bool) -> Result<f64> {
    if !value.is_finite() {
        return Err(invalid(method, &format!("{what} must be a finite number")));
    }
    if value < 0.0 || (value == 0.0 && !allow_zero) {
        let zero = if allow_zero { "zero or " } else { "" };
        return Err(invalid(method, &format!("{what} must be {zero}positive")));
    }
    Ok(value)
}

fn text(method: &'static str, what: &str, value: &str, max: usize) -> Result<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().count() > max {
        return Err(invalid(
            method,
            &format!("{what} must be a non-empty string of at most {max} characters"),
        ));
    }
    Ok(trimmed.to_owned())
}

fn locale(method: &'static str, l: Locale<'_>) -> Result<(String, String)> {
    let region = l.region_code;
    if region.len() != 2 || !region.chars().all(|c| c.is_ascii_uppercase()) {
        return Err(invalid(
            method,
            "region_code must be two upper-case letters, such as US",
        ));
    }
    let language = l.language_code;
    let mut parts = language.split('-');
    let head = parts.next().unwrap_or("");
    let rest_ok =
        parts.all(|p| (2..=8).contains(&p.len()) && p.chars().all(|c| c.is_ascii_alphanumeric()));
    let head_ok = (2..=3).contains(&head.len()) && head.chars().all(|c| c.is_ascii_lowercase());
    if !head_ok || !rest_ok {
        return Err(invalid(
            method,
            "language_code must be a language tag such as en or pt-BR",
        ));
    }
    Ok((region.to_owned(), language.to_owned()))
}

fn log_ids(method: &'static str, ids: &[&str]) -> Result<Vec<String>> {
    if ids.is_empty() {
        return Err(invalid(
            method,
            "log_ids must be a non-empty list of log ids",
        ));
    }
    let mut out: Vec<String> = Vec::new();
    for id in ids {
        let id = plain_id(method, "each log id", id)?;
        if !out.contains(&id) {
            out.push(id);
        }
    }
    Ok(out)
}

/// The logged item with `log_id` anywhere in a day's food log.
fn find_logged(node: &Value, log_id: &str) -> Option<Value> {
    match node {
        Value::Object(map) => {
            if map.get("logId").and_then(Value::as_str) == Some(log_id) {
                return Some(node.clone());
            }
            map.values().find_map(|v| find_logged(v, log_id))
        }
        Value::Array(items) => items.iter().find_map(|v| find_logged(v, log_id)),
        _ => None,
    }
}

impl GarminConnect {
    fn log_timestamp(&self) -> String {
        self.instant(None)
            .format("%Y-%m-%dT%H:%M:%S%.3fZ")
            .to_string()
    }

    async fn put_food_logs(&self, method: &'static str, day: &str, items: Value) -> Result<Value> {
        let body = json!({ "mealDate": day, "foodLogItems": items });
        self.write(
            method,
            Verb::Put,
            "/nutrition-service/food/logs",
            Some(&body),
        )
        .await
    }

    /// The day's food log, read to find the entries a change or a delete names.
    async fn food_log_of(&self, method: &'static str, day: &str) -> Result<Value> {
        self.read(method, &format!("/nutrition-service/food/logs/{day}"), &[])
            .await
    }

    /// `logFood(date, mealId, foodId, servingId, servings, source, mealTime, locale)`: log a
    /// food to a meal of a day. Take `meal_id` from `get_meals`, and the food, serving and
    /// source from a food search. **Answers 403 on the test account**, which has no nutrition access, so it could not be tried; the request follows python-garminconnect.
    #[expect(
        clippy::too_many_arguments,
        reason = "one argument per field of the app's request"
    )]
    pub async fn log_food(
        &self,
        date: DateTime<Utc>,
        meal_id: u64,
        food_id: &str,
        serving_id: &str,
        servings: f64,
        source: FoodSource,
        meal_time: NaiveTime,
        food_locale: Locale<'_>,
    ) -> Result<Value> {
        const METHOD: &str = "logFood";
        checked_id(METHOD, "mealId", meal_id)?;
        let food = plain_id(METHOD, "food_id", food_id)?;
        let serving = plain_id(METHOD, "serving_id", serving_id)?;
        let qty = amount(METHOD, "servings", servings, false)?;
        let (region, language) = locale(METHOD, food_locale)?;
        let item = json!({
            "logId": null,
            "logTimestamp": self.log_timestamp(),
            "logSource": LOG_SOURCE,
            "logCategory": "REGULAR_LOG",
            "mealTime": meal_time.format("%H:%M:%S").to_string(),
            "action": "ADD",
            "mealId": meal_id,
            "foodId": food,
            "servingId": serving,
            "source": source.key(),
            "regionCode": region,
            "languageCode": language,
            "servingQty": qty,
            "customMealId": null,
        });
        let day = self.date_string(Some(date));
        self.put_food_logs(METHOD, &day, json!([item])).await
    }

    /// `updateFoodLog(date, logId, edit)`: change the amount, serving, meal or time of a logged
    /// food. It reads the day's food log and sends an update that keeps every field the edit
    /// leaves out. **Answers 403 on the test account**, which has no nutrition access, so it could not be tried; the request follows python-garminconnect.
    pub async fn update_food_log(
        &self,
        date: DateTime<Utc>,
        log_id: &str,
        edit: &FoodLogEdit<'_>,
    ) -> Result<Value> {
        const METHOD: &str = "updateFoodLog";
        let log_id = plain_id(METHOD, "log_id", log_id)?;
        if edit.servings.is_none()
            && edit.serving_id.is_none()
            && edit.meal_id.is_none()
            && edit.meal_time.is_none()
        {
            return Err(invalid(METHOD, "nothing to change"));
        }
        let qty = edit
            .servings
            .map(|s| amount(METHOD, "servings", s, false))
            .transpose()?;
        let serving = edit
            .serving_id
            .map(|s| plain_id(METHOD, "serving_id", s))
            .transpose()?;
        if let Some(meal) = edit.meal_id {
            checked_id(METHOD, "mealId", meal)?;
        }
        let day = self.date_string(Some(date));
        let log = self.food_log_of(METHOD, &day).await?;
        let Some(old) = find_logged(&log, &log_id) else {
            return Err(invalid(
                METHOD,
                &format!("no logged food with id(s) [{log_id}] on {day}"),
            ));
        };
        let meta = old.get("foodMetaData").cloned().unwrap_or(Value::Null);
        let content = old.get("nutritionContent").cloned().unwrap_or(Value::Null);
        let food_id = meta.get("foodId").filter(|v| !v.is_null() && *v != "");
        let Some(food_id) = food_id else {
            return Err(invalid(
                METHOD,
                &format!(
                    "log {log_id} is not a logged food (a quick add?); delete it with \
                     delete_food_logs and add it again instead"
                ),
            ));
        };
        let kept = |key: &str| old.get(key).cloned().unwrap_or(Value::Null);
        let old_serving = match kept("servingId") {
            Value::Null => content.get("servingId").cloned().unwrap_or(Value::Null),
            other => other,
        };
        let item = json!({
            "logId": log_id,
            "logTimestamp": match kept("logTimestamp") {
                Value::Null => Value::String(self.log_timestamp()),
                other => other,
            },
            "logSource": LOG_SOURCE,
            "logCategory": match kept("logCategory") {
                Value::Null => Value::String("REGULAR_LOG".into()),
                other => other,
            },
            "mealTime": edit
                .meal_time
                .map_or_else(|| kept("mealTime"), |t| json!(t.format("%H:%M:%S").to_string())),
            "action": "UPDATE",
            "mealId": edit.meal_id.map_or_else(|| kept("mealId"), |m| json!(m)),
            "foodId": food_id,
            "servingId": serving.map_or(old_serving, Value::String),
            "source": meta.get("source").cloned().unwrap_or(Value::Null),
            "regionCode": meta.get("regionCode").cloned().unwrap_or(Value::Null),
            "languageCode": meta.get("languageCode").cloned().unwrap_or(Value::Null),
            "servingQty": qty.map_or_else(|| kept("servingQty"), |q| json!(q)),
            "customMealId": kept("customMealId"),
        });
        self.put_food_logs(METHOD, &day, json!([item])).await
    }

    /// `deleteFoodLogs(date, logIds)`: remove logged foods (and quick adds) from a day. The
    /// day's food log is read first, and nothing is deleted if an id is not on it. **Not run
    /// against a real account.**
    pub async fn delete_food_logs(&self, date: DateTime<Utc>, log_ids_: &[&str]) -> Result<Value> {
        const METHOD: &str = "deleteFoodLogs";
        let ids = log_ids(METHOD, log_ids_)?;
        let day = self.date_string(Some(date));
        let log = self.food_log_of(METHOD, &day).await?;
        let missing: Vec<&String> = ids
            .iter()
            .filter(|i| find_logged(&log, i).is_none())
            .collect();
        if !missing.is_empty() {
            let list: Vec<String> = missing.iter().map(|m| format!("'{m}'")).collect();
            return Err(invalid(
                METHOD,
                &format!("no logged food with id(s) [{}] on {day}", list.join(", ")),
            ));
        }
        let body = json!({ "logIds": ids });
        self.write(
            METHOD,
            Verb::Delete,
            &format!("/nutrition-service/food/logs/{day}"),
            Some(&body),
        )
        .await
    }

    /// `quickAddFood(date, mealId, mealTime, quickAdd)`: log calories (and optionally macros in
    /// grams) without picking a food. **Answers 403 on the test account**, which has no nutrition access, so it could not be tried; the request follows python-garminconnect.
    pub async fn quick_add_food(
        &self,
        date: DateTime<Utc>,
        meal_id: u64,
        meal_time: NaiveTime,
        quick: &QuickAdd<'_>,
    ) -> Result<Value> {
        const METHOD: &str = "quickAddFood";
        checked_id(METHOD, "mealId", meal_id)?;
        let name = match quick.name {
            None => Value::Null,
            Some(n) if n.chars().count() > 100 => {
                return Err(invalid(
                    METHOD,
                    "name must be a string of at most 100 characters",
                ));
            }
            Some(n) => match n.trim() {
                "" => Value::Null,
                t => json!(t),
            },
        };
        let mut macros = Map::new();
        let mut any_macro = false;
        for (key, value) in [
            ("carbs", quick.carbs),
            ("protein", quick.protein),
            ("fat", quick.fat),
        ] {
            let v = match value {
                None => Value::Null,
                Some(v) => {
                    let v = amount(METHOD, key, v, true)?;
                    any_macro |= v != 0.0;
                    json!(v)
                }
            };
            macros.insert(key.to_owned(), v);
        }
        if quick.calories == 0 && !any_macro {
            return Err(invalid(
                METHOD,
                "a quick add needs calories or at least one macro",
            ));
        }
        let mut item = Map::new();
        item.insert("name".into(), name);
        item.insert("logId".into(), Value::Null);
        item.insert("logTimestamp".into(), json!(self.log_timestamp()));
        item.insert("logSource".into(), json!(LOG_SOURCE));
        item.insert("logCategory".into(), json!("QUICK_ADD"));
        item.insert(
            "mealTime".into(),
            json!(meal_time.format("%H:%M:%S").to_string()),
        );
        item.insert("mealId".into(), json!(meal_id));
        item.insert("action".into(), json!("ADD"));
        item.insert("calories".into(), json!(quick.calories));
        item.extend(macros);
        let day = self.date_string(Some(date));
        let body = json!({ "mealDate": day, "quickAddItems": [Value::Object(item)] });
        self.write(
            METHOD,
            Verb::Put,
            "/nutrition-service/food/logs/quickAdd",
            Some(&body),
        )
        .await
    }

    /// `createCustomFood(food, locale)`: create a custom food with one serving. Log it with
    /// `log_food` and `FoodSource::Garmin`. **Answers 403 on the test account**, which has no nutrition access, so it could not be tried; the request follows python-garminconnect.
    pub async fn create_custom_food(
        &self,
        food: &NewCustomFood<'_>,
        food_locale: Locale<'_>,
    ) -> Result<Value> {
        const METHOD: &str = "createCustomFood";
        let name = text(METHOD, "name", food.name, 100)?;
        let brand = match food.brand_name {
            None | Some("") => None,
            Some(b) => Some(text(METHOD, "brand_name", b, 100)?),
        };
        let (region, language) = locale(METHOD, food_locale)?;
        let unit = text(METHOD, "serving_unit", food.serving_unit, 50)?;
        let units = amount(METHOD, "number_of_units", food.number_of_units, false)?;
        let calories = amount(METHOD, "calories", food.calories, true)?;
        let mut serving = Map::new();
        serving.insert("servingUnit".into(), json!(unit));
        serving.insert("numberOfUnits".into(), json!(units));
        serving.insert("calories".into(), json!(calories));
        for (key, value) in food.nutrients {
            if !NUTRIENTS.contains(key) {
                return Err(invalid(METHOD, &format!("unknown nutrient(s) ['{key}']")));
            }
            serving.insert(
                (*key).to_owned(),
                json!(amount(METHOD, &format!("nutrients[{key}]"), *value, true)?),
            );
        }
        let mut meta = Map::new();
        meta.insert("foodName".into(), json!(name));
        meta.insert(
            "foodType".into(),
            json!(if brand.is_some() { "BRAND" } else { "GENERIC" }),
        );
        meta.insert("regionCode".into(), json!(region));
        meta.insert("languageCode".into(), json!(language));
        if let Some(b) = brand {
            meta.insert("brandName".into(), json!(b));
        }
        let body = json!({
            "foodMetaData": Value::Object(meta),
            "nutritionContents": [Value::Object(serving)],
        });
        self.write(
            METHOD,
            Verb::Put,
            "/nutrition-service/customFood",
            Some(&body),
        )
        .await
    }

    /// `updateCustomFood(food)`: replace a custom food with a full food object that has its
    /// `foodMetaData.foodId` (without the id Garmin would create a new food). **Answers 403 on the
    /// test account**, which has no nutrition access, so it could not be tried.
    pub async fn update_custom_food(&self, food: &Value) -> Result<Value> {
        const METHOD: &str = "updateCustomFood";
        checked_object(METHOD, "food", food)?;
        let has_id = food
            .pointer("/foodMetaData/foodId")
            .is_some_and(|v| !v.is_null() && *v != "");
        if !has_id {
            return Err(invalid(
                METHOD,
                "food must have foodMetaData.foodId, or Garmin would create a new food",
            ));
        }
        self.write(
            METHOD,
            Verb::Put,
            "/nutrition-service/customFood",
            Some(food),
        )
        .await
    }

    /// `deleteCustomFood(foodId)`. **Answers 403 on the test account**, which has no nutrition access, so it could not be tried; the request follows python-garminconnect.
    pub async fn delete_custom_food(&self, food_id: &str) -> Result<Value> {
        const METHOD: &str = "deleteCustomFood";
        let id = plain_id(METHOD, "custom_food_id", food_id)?;
        self.write(
            METHOD,
            Verb::Delete,
            &format!("/nutrition-service/customFood/{id}"),
            None,
        )
        .await
    }

    /// `createCustomMeal(name, foods, locale)`: create a custom meal from foods in Garmin's
    /// database. **Answers 403 on the test account**, which has no nutrition access, so it could not be tried; the request follows python-garminconnect.
    pub async fn create_custom_meal(
        &self,
        name: &str,
        foods: &[MealFood<'_>],
        food_locale: Locale<'_>,
    ) -> Result<Value> {
        const METHOD: &str = "createCustomMeal";
        let name = text(METHOD, "name", name, 100)?;
        if foods.is_empty() {
            return Err(invalid(METHOD, "foods must be a non-empty list"));
        }
        let (region, language) = locale(METHOD, food_locale)?;
        let mut items = Vec::new();
        for food in foods {
            items.push(json!({
                "foodMetaData": {
                    "foodId": plain_id(METHOD, "food_id", food.food_id)?,
                    "source": food.source.key(),
                    "regionCode": region,
                    "languageCode": language,
                },
                "nutritionContent": {
                    "servingId": plain_id(METHOD, "serving_id", food.serving_id)?,
                },
                "servingQty": amount(METHOD, "servings", food.servings, false)?,
            }));
        }
        let body = json!({ "customMeal": { "name": name, "foods": items } });
        self.write(
            METHOD,
            Verb::Put,
            "/nutrition-service/customMeal",
            Some(&body),
        )
        .await
    }

    /// `updateCustomMeal(meal)`: replace a custom meal with a full meal object that has its
    /// `customMealId`. **Answers 403 on the test account**, which has no nutrition access, so it could not be tried; the request follows python-garminconnect.
    pub async fn update_custom_meal(&self, meal: &Value) -> Result<Value> {
        const METHOD: &str = "updateCustomMeal";
        checked_object(METHOD, "meal", meal)?;
        if meal.get("customMealId").is_none_or(Value::is_null) {
            return Err(invalid(
                METHOD,
                "meal must have customMealId, or Garmin would create a new meal",
            ));
        }
        let body = json!({ "customMeal": meal });
        self.write(
            METHOD,
            Verb::Put,
            "/nutrition-service/customMeal",
            Some(&body),
        )
        .await
    }

    /// `deleteCustomMeal(customMealId)`. **Answers 403 on the test account**, which has no nutrition access, so it could not be tried; the request follows python-garminconnect.
    pub async fn delete_custom_meal(&self, custom_meal_id: u64) -> Result<Value> {
        const METHOD: &str = "deleteCustomMeal";
        checked_id(METHOD, "customMealId", custom_meal_id)?;
        self.write(
            METHOD,
            Verb::Delete,
            &format!("/nutrition-service/customMeal/{custom_meal_id}"),
            None,
        )
        .await
    }
}
