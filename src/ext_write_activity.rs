//! Activity writes: edits, manual activities and photos. **Checked against a real account**,
//! with everything reverted; the requests follow python-garminconnect (see `docs/endpoints.md`). The activity id goes into the
//! body as a string, as that library sends it.

use crate::client::GarminConnect;
use crate::error::{Error, Result};
use crate::ext_args::{checked_id, checked_object, checked_uuid, invalid};
use crate::ext_write::Verb;
use crate::http::FilePart;
use serde_json::{json, Map, Value};

/// `{ "activityId": "<id>", <key>: <value> }`: the body of a one-field edit.
fn one_field(activity_id: u64, key: &str, value: Value) -> Map<String, Value> {
    let mut body = Map::new();
    body.insert(
        "activityId".to_owned(),
        Value::String(activity_id.to_string()),
    );
    body.insert(key.to_owned(), value);
    body
}
use std::path::Path;

/// The `image/*` type of a photo file, by extension.
fn image_type(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => Some("image/jpeg"),
        "png" => Some("image/png"),
        _ => None,
    }
}

impl GarminConnect {
    /// PUT a body to one activity.
    async fn put_activity(
        &self,
        method: &'static str,
        activity_id: u64,
        body: Map<String, Value>,
    ) -> Result<Value> {
        self.write(
            method,
            Verb::Put,
            &format!("/activity-service/activity/{activity_id}"),
            Some(&Value::Object(body)),
        )
        .await
    }

    /// `updateActivity(activityId, fields)`: change one or more fields of an activity in one
    /// call (`activityName`, `description`, `activityTypeDTO`, `eventTypeDTO`, `metadataDTO`,
    /// `accessControlRuleDTO`, ...), with the value shapes `get_activity` shows.
    /// **Checked against a real account.**
    pub async fn update_activity(&self, activity_id: u64, fields: &Value) -> Result<Value> {
        const METHOD: &str = "updateActivity";
        checked_id(METHOD, "activityId", activity_id)?;
        checked_object(METHOD, "fields", fields)?;
        let Value::Object(map) = fields else {
            unreachable!("checked_object accepts objects only")
        };
        if map.keys().any(String::is_empty) {
            return Err(invalid(METHOD, "fields must be keyed by non-empty strings"));
        }
        // the fields first, then the id (an `activityId` among them is replaced in place)
        let mut body = map.clone();
        body.insert(
            "activityId".to_owned(),
            Value::String(activity_id.to_string()),
        );
        self.put_activity(METHOD, activity_id, body).await
    }

    /// `putActivityRaw(activityId, body)`: PUT `/activity-service/activity/{id}` with `body`
    /// exactly as given: no key is added, checked or reordered (`update_activity` puts
    /// `activityId` into the body and refuses an empty key). For a caller that builds Garmin's
    /// own payload, such as a name, a description, a type or a session edit. The request is
    /// the one `update_activity` sends (**checked against a real account**); what Garmin does
    /// with a payload it does not know is up to Garmin.
    pub async fn put_activity_raw(&self, activity_id: u64, body: &Value) -> Result<Value> {
        const METHOD: &str = "putActivityRaw";
        checked_id(METHOD, "activityId", activity_id)?;
        self.write(
            METHOD,
            Verb::Put,
            &format!("/activity-service/activity/{activity_id}"),
            Some(body),
        )
        .await
    }

    /// `setActivityName(activityId, title)`. **Checked against a real account.**
    pub async fn set_activity_name(&self, activity_id: u64, title: &str) -> Result<Value> {
        const METHOD: &str = "setActivityName";
        checked_id(METHOD, "activityId", activity_id)?;
        let body = one_field(activity_id, "activityName", json!(title));
        self.put_activity(METHOD, activity_id, body).await
    }

    /// `setActivityDescription(activityId, description)`. **Checked against a real account.**
    pub async fn set_activity_description(
        &self,
        activity_id: u64,
        description: &str,
    ) -> Result<Value> {
        const METHOD: &str = "setActivityDescription";
        checked_id(METHOD, "activityId", activity_id)?;
        let body = one_field(activity_id, "description", json!(description));
        self.put_activity(METHOD, activity_id, body).await
    }

    /// `setActivityType(activityId, typeId, typeKey, parentTypeId)`: the ids and keys are the
    /// ones `get_activity_types` lists. **Checked against a real account.**
    pub async fn set_activity_type(
        &self,
        activity_id: u64,
        type_id: i64,
        type_key: &str,
        parent_type_id: i64,
    ) -> Result<Value> {
        const METHOD: &str = "setActivityType";
        checked_id(METHOD, "activityId", activity_id)?;
        let body = one_field(
            activity_id,
            "activityTypeDTO",
            json!({"typeId": type_id, "typeKey": type_key, "parentTypeId": parent_type_id}),
        );
        self.put_activity(METHOD, activity_id, body).await
    }

    /// `setActivityFavorite(activityId, favorite)`. **Checked against a real account.**
    pub async fn set_activity_favorite(&self, activity_id: u64, favorite: bool) -> Result<Value> {
        const METHOD: &str = "setActivityFavorite";
        checked_id(METHOD, "activityId", activity_id)?;
        let body = one_field(activity_id, "metadataDTO", json!({ "favorite": favorite }));
        self.put_activity(METHOD, activity_id, body).await
    }

    /// `createManualActivityFromJson(payload)`: create an activity from a full activity object.
    /// **Checked against a real account.**
    pub async fn create_manual_activity_from_json(&self, payload: &Value) -> Result<Value> {
        const METHOD: &str = "createManualActivityFromJson";
        checked_object(METHOD, "payload", payload)?;
        self.write(
            METHOD,
            Verb::Post,
            "/activity-service/activity",
            Some(payload),
        )
        .await
    }

    /// `createManualActivity(start, timeZone, typeKey, distanceKm, durationMin, name)`: create a
    /// private activity by hand. `start_datetime` is local time like `2023-12-02T10:00:00.000`,
    /// `time_zone` an IANA name such as `Europe/Paris`, `type_key` the activity type key
    /// (`running`, `resort_skiing`, ...). **Checked against a real account.**
    pub async fn create_manual_activity(
        &self,
        start_datetime: &str,
        time_zone: &str,
        type_key: &str,
        distance_km: f64,
        duration_min: u32,
        activity_name: &str,
    ) -> Result<Value> {
        const METHOD: &str = "createManualActivity";
        for (what, value) in [
            ("start_datetime", start_datetime),
            ("time_zone", time_zone),
            ("type_key", type_key),
        ] {
            if value.trim().is_empty() {
                return Err(invalid(
                    METHOD,
                    &format!("{what} must be a non-empty string"),
                ));
            }
        }
        if !distance_km.is_finite() || distance_km < 0.0 {
            return Err(invalid(
                METHOD,
                "distance_km must be a number that is not negative",
            ));
        }
        if duration_min == 0 {
            return Err(invalid(METHOD, "duration_min must be at least 1"));
        }
        crate::ext_write_sleep::zone(METHOD, time_zone)?;
        if chrono::NaiveDateTime::parse_from_str(start_datetime, "%Y-%m-%dT%H:%M:%S%.f").is_err() {
            return Err(invalid(
                METHOD,
                "start_datetime must be local time like 2023-12-02T10:00:00.000",
            ));
        }
        let payload = json!({
            "activityTypeDTO": {"typeKey": type_key},
            "accessControlRuleDTO": {"typeId": 2, "typeKey": "private"},
            "timeZoneUnitDTO": {"unitKey": time_zone},
            "activityName": activity_name,
            "metadataDTO": {"autoCalcCalories": true},
            "summaryDTO": {
                "startTimeLocal": start_datetime,
                "distance": distance_km * 1000.0,
                "duration": u64::from(duration_min) * 60,
            },
        });
        self.write(
            METHOD,
            Verb::Post,
            "/activity-service/activity",
            Some(&payload),
        )
        .await
    }

    /// `uploadActivityImage(activityId, path)`: add a photo (a `.jpg`, `.jpeg` or `.png` file)
    /// to an activity. The answer is the new image with its `imageId`. **Checked against a real account.**
    pub async fn upload_activity_image(&self, activity_id: u64, path: &Path) -> Result<Value> {
        const METHOD: &str = "uploadActivityImage";
        checked_id(METHOD, "activityId", activity_id)?;
        let Some(content_type) = image_type(path) else {
            let ext = path
                .extension()
                .map_or_else(String::new, |e| format!(".{}", e.to_string_lossy()));
            return Err(invalid(
                METHOD,
                &format!("Invalid image file type '{ext}'. Allowed: .jpeg, .jpg, .png"),
            ));
        };
        let bytes = tokio::fs::read(path).await.map_err(|e| {
            invalid(
                METHOD,
                &format!("Failed to read image file {}: {e}", path.display()),
            )
        })?;
        let filename = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        let part = FilePart {
            field: "file",
            filename: &filename,
            content_type,
            bytes: &bytes,
        };
        let url = self
            .urls
            .api_path(&format!("/activity-service/activity/{activity_id}/image"));
        self.client
            .post_multipart(&url, &part)
            .await
            .map_err(|e| Error::wrapped(METHOD, e))
    }

    /// `deleteActivityImage(activityId, imageId)`: remove a photo; `image_id` is the `imageId`
    /// of the image. **Checked against a real account.**
    pub async fn delete_activity_image(&self, activity_id: u64, image_id: &str) -> Result<Value> {
        const METHOD: &str = "deleteActivityImage";
        checked_id(METHOD, "activityId", activity_id)?;
        checked_uuid(METHOD, "imageId", image_id)?;
        self.write(
            METHOD,
            Verb::Delete,
            &format!("/activity-service/activity/{activity_id}/image/{image_id}"),
            None,
        )
        .await
    }
}
