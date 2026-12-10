//! Activity reads that go beyond the JavaScript original (extensions): search with filters,
//! the previous and next activity. Paths confirmed against a real account
//! (`docs/endpoints.md`). Like the other extensions they return a [`serde_json::Value`] and
//! wrap every error as `Error in <method>: <message>`.

use crate::client::GarminConnect;
use crate::error::{Error, Result};
use chrono::{DateTime, Utc};
use serde_json::{json, Value};

/// What [`GarminConnect::search_activities`] narrows the list to. Everything left out is not
/// sent. Garmin wants a `start_date` whenever it gets an `end_date`.
#[derive(Debug, Clone, Default)]
pub struct ActivityFilters {
    /// An activity type key such as `running` or `cycling`.
    pub activity_type: Option<String>,
    /// A sub-type key such as `trail_running`.
    pub sub_activity_type: Option<String>,
    /// The first day (inclusive), in the client's time zone.
    pub start_date: Option<DateTime<Utc>>,
    /// The last day (inclusive), in the client's time zone.
    pub end_date: Option<DateTime<Utc>>,
    /// Oldest first. Newest first is Garmin's default and is not sent.
    pub ascending: bool,
    /// Text to find in the activity's name.
    pub search: Option<String>,
}

impl GarminConnect {
    /// `searchActivities(start, limit, filters)`: one page of the activity list, narrowed by
    /// `filters`. Page by raising `start` by `limit`.
    pub async fn search_activities(
        &self,
        start: i64,
        limit: i64,
        filters: &ActivityFilters,
    ) -> Result<Value> {
        let (start, limit) = (start.to_string(), limit.to_string());
        let from = filters.start_date.map(|d| self.date_string(Some(d)));
        let to = filters.end_date.map(|d| self.date_string(Some(d)));
        let query = [
            ("start", Some(start.as_str())),
            ("limit", Some(limit.as_str())),
            ("activityType", filters.activity_type.as_deref()),
            ("subActivityType", filters.sub_activity_type.as_deref()),
            ("startDate", from.as_deref()),
            ("endDate", to.as_deref()),
            ("sortOrder", filters.ascending.then_some("asc")),
            ("search", filters.search.as_deref()),
        ];
        self.read(
            "searchActivities",
            "/activitylist-service/activities/search/activities",
            &query,
        )
        .await
    }

    /// `getAdjacentActivities(activityId)`: the activity before (`previous`, older) and the one
    /// after (`next`, newer) this one, each as Garmin answers it (`{"activityId": ..}`, with a
    /// `null` id at the end of the list).
    pub async fn get_adjacent_activities(&self, activity_id: u64) -> Result<Value> {
        const METHOD: &str = "getAdjacentActivities";
        let id = checked_id(METHOD, activity_id)?;
        let previous = self
            .read(
                METHOD,
                &format!("/activity-service/activity/{id}/prev"),
                &[],
            )
            .await?;
        let next = self
            .read(
                METHOD,
                &format!("/activity-service/activity/{id}/next"),
                &[],
            )
            .await?;
        Ok(json!({"previous": previous, "next": next}))
    }
}

/// An activity id of `0` is rejected before any request, like `getActivity`.
pub(crate) fn checked_id(method: &'static str, activity_id: u64) -> Result<u64> {
    if activity_id == 0 {
        return Err(Error::InMethod {
            method,
            message: Error::MissingActivityId.to_string(),
        });
    }
    Ok(activity_id)
}
