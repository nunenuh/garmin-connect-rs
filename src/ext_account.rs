//! Reads of the account's own objects that go beyond the JavaScript original (extensions):
//! gear, then (in later steps) devices, personal records, badges, goals and more. Paths
//! confirmed against a real account (`docs/endpoints.md`). Like the other extensions they
//! return a [`serde_json::Value`] and wrap every error as `Error in <method>: <message>`.

use crate::client::GarminConnect;
use crate::error::{Error, Result};
use serde_json::Value;

/// A name or id that goes into a path must be one path segment of letters, digits and `-`
/// (Garmin's UUIDs are): nothing else can reach another path or add a query.
fn checked_segment(method: &'static str, what: &'static str, value: &str) -> Result<()> {
    let message = if value.is_empty() {
        format!("Missing {what}")
    } else if value.len() > 64 || !value.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        format!("Invalid {what}")
    } else {
        return Ok(());
    };
    Err(Error::InMethod { method, message })
}

impl GarminConnect {
    /// The profile's `profileId`, read once with `getUserProfile` and kept. Gear is keyed by it.
    async fn profile_id_for(&self, method: &'static str) -> Result<&str> {
        self.profile_id().await.map_err(|e| Error::InMethod {
            method,
            message: e.to_string(),
        })
    }

    /// `getGearList()`: all gear (shoes, bikes and more) with its make, model, status and
    /// dates. Each entry's `uuid` is what the other gear reads take.
    pub async fn get_gear_list(&self) -> Result<Value> {
        const METHOD: &str = "getGearList";
        let id = self.profile_id_for(METHOD).await?;
        self.read(
            METHOD,
            "/gear-service/gear/filterGear",
            &[("userProfilePk", Some(id))],
        )
        .await
    }

    /// `getGearDefaults()`: which gear is the default for each activity type.
    pub async fn get_gear_defaults(&self) -> Result<Value> {
        const METHOD: &str = "getGearDefaults";
        let id = self.profile_id_for(METHOD).await?;
        self.read(
            METHOD,
            &format!("/gear-service/gear/user/{id}/activityTypes"),
            &[],
        )
        .await
    }

    /// `getGearDetails(uuid)`: one piece of gear.
    pub async fn get_gear_details(&self, uuid: &str) -> Result<Value> {
        const METHOD: &str = "getGearDetails";
        checked_segment(METHOD, "gearUuid", uuid)?;
        self.read(METHOD, &format!("/gear-service/gear/{uuid}"), &[])
            .await
    }

    /// `getGearStats(uuid)`: the activities and distance logged with a piece of gear.
    pub async fn get_gear_stats(&self, uuid: &str) -> Result<Value> {
        const METHOD: &str = "getGearStats";
        checked_segment(METHOD, "gearUuid", uuid)?;
        self.read(METHOD, &format!("/gear-service/gear/stats/{uuid}"), &[])
            .await
    }

    /// `getGearActivities(uuid, start, limit)`: one page of the activities that used a piece of
    /// gear. Page by raising `start` by `limit`.
    pub async fn get_gear_activities(&self, uuid: &str, start: i64, limit: i64) -> Result<Value> {
        const METHOD: &str = "getGearActivities";
        checked_segment(METHOD, "gearUuid", uuid)?;
        let (start, limit) = (start.to_string(), limit.to_string());
        self.read(
            METHOD,
            &format!("/activitylist-service/activities/{uuid}/gear"),
            &[
                ("start", Some(start.as_str())),
                ("limit", Some(limit.as_str())),
            ],
        )
        .await
    }
}
