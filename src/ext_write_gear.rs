//! Gear writes: create, edit, retire and delete gear, default gear per activity type, and the
//! link between gear and an activity. **Checked against a real account**, with everything
//! reverted, except the legacy `set_gear_default`, which answers 404 there. The requests follow
//! python-garminconnect (see `docs/endpoints.md`). An edit needs the gear first, so the two v2
//! reads it uses (the list and one gear; both confirmed against a real account) are here too.
//!
//! Gear has two uuid forms: the legacy reads (`get_gear_list`, `get_gear_details`) give an
//! undashed one, and the v2 calls want the dashed one that `get_gear_list_v2` gives.

use crate::client::GarminConnect;
use crate::error::Result;
use crate::ext_args::{checked_id, checked_uuid, invalid};
use crate::ext_write::Verb;
use chrono::{DateTime, Utc};
use serde_json::{json, Value};

/// A sport or gear key: letters and underscores, upper-cased.
pub(crate) fn sport_key(method: &'static str, what: &'static str, value: &str) -> Result<String> {
    let key = value.trim().to_ascii_uppercase();
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_uppercase() || c == '_') {
        return Err(invalid(
            method,
            &format!("{what} must contain only letters and underscores"),
        ));
    }
    Ok(key)
}

fn non_empty(method: &'static str, what: &'static str, value: &str) -> Result<()> {
    if value.trim().is_empty() {
        return Err(invalid(
            method,
            &format!("{what} must be a non-empty string"),
        ));
    }
    Ok(())
}

/// A retirement threshold: positive and finite, scaled to whole units (ties to even, like
/// python's `round`), at least one unit.
fn threshold(
    method: &'static str,
    what: &'static str,
    value: f64,
    scale: f64,
    unit: &str,
) -> Result<i64> {
    if !value.is_finite() || value <= 0.0 {
        return Err(invalid(
            method,
            &format!("{what} must be a positive number"),
        ));
    }
    let units = (value * scale).round_ties_even();
    if units < 1.0 {
        return Err(invalid(
            method,
            &format!("{what} is smaller than one {unit}, which would mean no threshold"),
        ));
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a whole, finite, positive number"
    )]
    Ok(units as i64)
}

fn activity_types(method: &'static str, keys: &[String]) -> Result<Value> {
    let mut out = Vec::with_capacity(keys.len());
    for key in keys {
        non_empty(method, "activity type keys", key)?;
        // Garmin only knows the lower-case keys that `get_activity_types` lists
        out.push(json!({"activityTypeKey": key.to_lowercase(), "defaultGear": true, "preferredGear": false}));
    }
    Ok(Value::Array(out))
}

/// A new piece of gear. Only `SHOES` with `DISTANCE` tracking was confirmed by
/// python-garminconnect against a real account; other keys are upper-cased and sent as given.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct NewGear {
    /// The category, such as `SHOES` (letters and underscores; sent upper-case).
    pub gear_type: String,
    /// The make, such as `Anta`.
    pub brand: String,
    /// The model, such as `A-Flash`.
    pub model: String,
    /// The nickname shown in Garmin Connect.
    pub name: String,
    /// The day it was first used.
    pub first_use_date: DateTime<Utc>,
    /// How usage is tracked, `DISTANCE` or `TIME` (sent upper-case).
    pub usage_type: String,
    /// A retirement threshold in kilometres (`None` is none; it must be positive).
    pub max_usage_distance_km: Option<f64>,
    /// A retirement threshold in minutes (`None` is none; it must be positive).
    pub max_usage_duration_min: Option<f64>,
    /// Free-text notes.
    pub notes: String,
    /// Lowercase activity type keys (such as `running`) the gear is the default for.
    pub activity_type_keys: Vec<String>,
}

impl NewGear {
    /// Gear tracked by `DISTANCE`, with no threshold, notes or default activity types.
    #[must_use]
    pub fn new(
        gear_type: &str,
        brand: &str,
        model: &str,
        name: &str,
        first_use_date: DateTime<Utc>,
    ) -> Self {
        Self {
            gear_type: gear_type.to_owned(),
            brand: brand.to_owned(),
            model: model.to_owned(),
            name: name.to_owned(),
            first_use_date,
            usage_type: "DISTANCE".to_owned(),
            max_usage_distance_km: None,
            max_usage_duration_min: None,
            notes: String::new(),
            activity_type_keys: Vec::new(),
        }
    }

    /// Track usage by `DISTANCE` or `TIME` (sent upper-case).
    #[must_use]
    pub fn usage_type(mut self, usage_type: impl Into<String>) -> Self {
        self.usage_type = usage_type.into();
        self
    }

    /// Retire the gear after this many kilometres (must be positive).
    #[must_use]
    pub const fn max_usage_distance_km(mut self, km: f64) -> Self {
        self.max_usage_distance_km = Some(km);
        self
    }

    /// Retire the gear after this many minutes (must be positive).
    #[must_use]
    pub const fn max_usage_duration_min(mut self, minutes: f64) -> Self {
        self.max_usage_duration_min = Some(minutes);
        self
    }

    /// Free-text notes.
    #[must_use]
    pub fn notes(mut self, notes: impl Into<String>) -> Self {
        self.notes = notes.into();
        self
    }

    /// The lowercase activity type keys (such as `running`) the gear is the default for.
    #[must_use]
    pub fn activity_type_keys<I, S>(mut self, keys: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.activity_type_keys = keys.into_iter().map(Into::into).collect();
        self
    }
}

/// The fields of a piece of gear to change; `None` leaves a field as it is.
/// `max_usage_distance_km` and `max_usage_duration_min` of `0.0` remove a threshold, and `notes`
/// of `""` clears the notes.
#[derive(Debug, Clone, PartialEq, Default)]
#[non_exhaustive]
pub struct GearEdit {
    /// A new nickname.
    pub name: Option<String>,
    /// A new make.
    pub brand: Option<String>,
    /// A new model.
    pub model: Option<String>,
    /// A new category.
    pub gear_type: Option<String>,
    /// A new first-use day.
    pub first_use_date: Option<DateTime<Utc>>,
    /// A new way to track usage, `DISTANCE` or `TIME`.
    pub usage_type: Option<String>,
    /// A new distance threshold in kilometres; `0.0` removes it.
    pub max_usage_distance_km: Option<f64>,
    /// A new duration threshold in minutes; `0.0` removes it.
    pub max_usage_duration_min: Option<f64>,
    /// New notes.
    pub notes: Option<String>,
    /// The activity types the gear is the default for; replaces the current list.
    pub activity_type_keys: Option<Vec<String>>,
}

impl GearEdit {
    /// An edit that changes nothing; add fields with the methods below.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A new nickname.
    #[must_use]
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// A new make.
    #[must_use]
    pub fn brand(mut self, brand: impl Into<String>) -> Self {
        self.brand = Some(brand.into());
        self
    }

    /// A new model.
    #[must_use]
    pub fn model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// A new category.
    #[must_use]
    pub fn gear_type(mut self, gear_type: impl Into<String>) -> Self {
        self.gear_type = Some(gear_type.into());
        self
    }

    /// A new first-use day.
    #[must_use]
    pub const fn first_use_date(mut self, day: DateTime<Utc>) -> Self {
        self.first_use_date = Some(day);
        self
    }

    /// A new way to track usage, `DISTANCE` or `TIME`.
    #[must_use]
    pub fn usage_type(mut self, usage_type: impl Into<String>) -> Self {
        self.usage_type = Some(usage_type.into());
        self
    }

    /// A new distance threshold in kilometres; `0.0` removes it.
    #[must_use]
    pub const fn max_usage_distance_km(mut self, km: f64) -> Self {
        self.max_usage_distance_km = Some(km);
        self
    }

    /// A new duration threshold in minutes; `0.0` removes it.
    #[must_use]
    pub const fn max_usage_duration_min(mut self, minutes: f64) -> Self {
        self.max_usage_duration_min = Some(minutes);
        self
    }

    /// New notes; `""` clears them.
    #[must_use]
    pub fn notes(mut self, notes: impl Into<String>) -> Self {
        self.notes = Some(notes.into());
        self
    }

    /// The activity types the gear is the default for; replaces the current list.
    #[must_use]
    pub fn activity_type_keys<I, S>(mut self, keys: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.activity_type_keys = Some(keys.into_iter().map(Into::into).collect());
        self
    }
}

/// Whether gear is in use or retired.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum GearStatus {
    /// In use.
    Active,
    /// Retired.
    Retired,
}

impl GearStatus {
    const fn key(self) -> &'static str {
        match self {
            Self::Active => "ACTIVE",
            Self::Retired => "RETIRED",
        }
    }
}

impl GarminConnect {
    /// `createGear(gear)`: create a piece of gear; the answer is the new gear. **Checked against
    /// a real account.**
    pub async fn create_gear(&self, gear: &NewGear) -> Result<Value> {
        const METHOD: &str = "createGear";
        let gear_type = sport_key(METHOD, "gear_type", &gear.gear_type)?;
        let usage_type = sport_key(METHOD, "usage_type", &gear.usage_type)?;
        non_empty(METHOD, "brand", &gear.brand)?;
        non_empty(METHOD, "model", &gear.model)?;
        non_empty(METHOD, "name", &gear.name)?;
        let meters = gear
            .max_usage_distance_km
            .map(|km| threshold(METHOD, "max_usage_distance_km", km, 1000.0, "metre"))
            .transpose()?
            .unwrap_or(0);
        let seconds = gear
            .max_usage_duration_min
            .map(|min| threshold(METHOD, "max_usage_duration_min", min, 60.0, "second"))
            .transpose()?
            .unwrap_or(0);
        let body = json!({
            "uuid": null,
            "gearType": gear_type,
            "brand": gear.brand,
            "model": gear.model,
            "name": gear.name,
            "firstUseDate": self.date_string(Some(gear.first_use_date)),
            "maxUsageDate": null,
            "maxUsageDistanceMeters": meters,
            "maxUsageDurationSeconds": seconds,
            "usageType": usage_type,
            "notes": if gear.notes.is_empty() { Value::Null } else { json!(gear.notes) },
            "associatedActivityTypes": activity_types(METHOD, &gear.activity_type_keys)?,
        });
        self.write(METHOD, Verb::Post, "/gear-service/gear/v2", Some(&body))
            .await
    }

    /// `updateGear(uuid, edit)`: change fields of a piece of gear. Garmin rejects a partial body,
    /// so this reads the gear (`get_gear_details_v2`), replaces the fields in `edit`, sends the
    /// whole object back and returns the gear read again. Take the dashed uuid from
    /// `get_gear_list_v2`. **Checked against a real account.**
    pub async fn update_gear(&self, gear_uuid: &str, edit: &GearEdit) -> Result<Value> {
        const METHOD: &str = "updateGear";
        checked_uuid(METHOD, "gearUuid", gear_uuid)?;
        // check everything before the first request
        let mut changes: Vec<(&str, Value)> = Vec::new();
        for (key, what, value) in [
            ("name", "name", &edit.name),
            ("brand", "brand", &edit.brand),
            ("model", "model", &edit.model),
        ] {
            if let Some(v) = value {
                non_empty(METHOD, what, v)?;
                changes.push((key, json!(v)));
            }
        }
        if let Some(v) = &edit.gear_type {
            changes.push(("gearType", json!(sport_key(METHOD, "gear_type", v)?)));
        }
        if let Some(v) = &edit.usage_type {
            changes.push(("usageType", json!(sport_key(METHOD, "usage_type", v)?)));
        }
        if let Some(day) = edit.first_use_date {
            changes.push(("firstUseDate", json!(self.date_string(Some(day)))));
        }
        if let Some(km) = edit.max_usage_distance_km {
            let meters = if km == 0.0 {
                0
            } else {
                threshold(METHOD, "max_usage_distance_km", km, 1000.0, "metre")?
            };
            changes.push(("maxUsageDistanceMeters", json!(meters)));
        }
        if let Some(min) = edit.max_usage_duration_min {
            let seconds = if min == 0.0 {
                0
            } else {
                threshold(METHOD, "max_usage_duration_min", min, 60.0, "second")?
            };
            changes.push(("maxUsageDurationSeconds", json!(seconds)));
        }
        if let Some(v) = &edit.notes {
            // Garmin refuses an empty string (1 to 2000 characters); null clears the notes.
            changes.push(("notes", if v.is_empty() { Value::Null } else { json!(v) }));
        }
        if let Some(keys) = &edit.activity_type_keys {
            changes.push(("associatedActivityTypes", activity_types(METHOD, keys)?));
        }
        if changes.is_empty() {
            return Err(invalid(METHOD, "nothing to change"));
        }

        let path = format!("/gear-service/gear/v2/{gear_uuid}");
        let current = self.read(METHOD, &path, &[]).await?;
        let Value::Object(mut gear) = current else {
            return Err(invalid(METHOD, &format!("Gear {gear_uuid} not found")));
        };
        if gear.is_empty() {
            return Err(invalid(METHOD, &format!("Gear {gear_uuid} not found")));
        }
        for (key, value) in changes {
            gear.insert(key.to_owned(), value);
        }
        self.write(METHOD, Verb::Put, &path, Some(&Value::Object(gear)))
            .await?;
        self.read(METHOD, &path, &[]).await
    }

    /// `setGearStatus(uuid, status)`: retire a piece of gear or make it active again (dashed
    /// uuid). **Checked against a real account.**
    pub async fn set_gear_status(&self, gear_uuid: &str, status: GearStatus) -> Result<Value> {
        const METHOD: &str = "setGearStatus";
        checked_uuid(METHOD, "gearUuid", gear_uuid)?;
        self.write(
            METHOD,
            Verb::Put,
            &format!("/gear-service/gear/v2/{gear_uuid}/status/{}", status.key()),
            None,
        )
        .await
    }

    /// `deleteGear(uuid)` (dashed uuid). **Checked against a real account.**
    pub async fn delete_gear(&self, gear_uuid: &str) -> Result<Value> {
        const METHOD: &str = "deleteGear";
        checked_uuid(METHOD, "gearUuid", gear_uuid)?;
        self.write(
            METHOD,
            Verb::Delete,
            &format!("/gear-service/gear/v2/{gear_uuid}"),
            None,
        )
        .await
    }

    /// `addGearToActivity(uuid, activityId)`: link gear to an activity. **Checked against a real account.**
    pub async fn add_gear_to_activity(&self, gear_uuid: &str, activity_id: u64) -> Result<Value> {
        const METHOD: &str = "addGearToActivity";
        checked_uuid(METHOD, "gearUuid", gear_uuid)?;
        checked_id(METHOD, "activityId", activity_id)?;
        self.write(
            METHOD,
            Verb::Put,
            &format!("/gear-service/gear/link/{gear_uuid}/activity/{activity_id}"),
            None,
        )
        .await
    }

    /// `removeGearFromActivity(uuid, activityId)`: unlink gear from an activity. Checked
    /// against a real account.
    pub async fn remove_gear_from_activity(
        &self,
        gear_uuid: &str,
        activity_id: u64,
    ) -> Result<Value> {
        const METHOD: &str = "removeGearFromActivity";
        checked_uuid(METHOD, "gearUuid", gear_uuid)?;
        checked_id(METHOD, "activityId", activity_id)?;
        self.write(
            METHOD,
            Verb::Put,
            &format!("/gear-service/gear/unlink/{gear_uuid}/activity/{activity_id}"),
            None,
        )
        .await
    }
}
