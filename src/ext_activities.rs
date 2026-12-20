//! Activity reads that go beyond the JavaScript original (extensions): search with filters,
//! the previous and next activity. Paths confirmed against a real account
//! (`docs/endpoints.md`). Like the other extensions they return a [`serde_json::Value`] and
//! wrap every error as `Error in <method>: <message>`.

use crate::client::GarminConnect;
use crate::error::{Error, Result};
use crate::ext_args::checked_page;
use chrono::{DateTime, Utc};
use serde_json::{json, Value};

/// What [`GarminConnect::search_activities`] narrows the list to. Everything left out is not
/// sent. Garmin wants a `start_date` whenever it gets an `end_date`.
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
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

impl ActivityFilters {
    /// No filter: every field left out.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Only this activity type, such as `running`.
    #[must_use]
    pub fn activity_type(mut self, key: &str) -> Self {
        self.activity_type = Some(key.to_owned());
        self
    }

    /// Only this sub-type, such as `trail_running`.
    #[must_use]
    pub fn sub_activity_type(mut self, key: &str) -> Self {
        self.sub_activity_type = Some(key.to_owned());
        self
    }

    /// From this day (inclusive).
    #[must_use]
    pub const fn start_date(mut self, day: DateTime<Utc>) -> Self {
        self.start_date = Some(day);
        self
    }

    /// Up to this day (inclusive); Garmin also wants a start date.
    #[must_use]
    pub const fn end_date(mut self, day: DateTime<Utc>) -> Self {
        self.end_date = Some(day);
        self
    }

    /// Oldest first.
    #[must_use]
    pub const fn ascending(mut self) -> Self {
        self.ascending = true;
        self
    }

    /// Only activities whose name holds this text.
    #[must_use]
    pub fn search(mut self, text: &str) -> Self {
        self.search = Some(text.to_owned());
        self
    }
}

impl GarminConnect {
    /// `searchActivities(start, limit, filters)`: one page of the activity list, narrowed by
    /// `filters`. Page by raising `start` by `limit`. Either date alone narrows the list (checked
    /// on a real account); `start` and `limit` must not be negative.
    pub async fn search_activities(
        &self,
        start: i64,
        limit: i64,
        filters: &ActivityFilters,
    ) -> Result<Value> {
        checked_page("searchActivities", start, limit)?;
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

    /// `getActivityDetails(activityId, maxChartSize, maxPolylineSize)`: the activity's metric
    /// series (`activityDetailMetrics`, described by `metricDescriptors`), its GPS polyline and
    /// heart rate. The two sizes ask for about that many points (Garmin may return a few more); left out,
    /// Garmin picks them.
    pub async fn get_activity_details(
        &self,
        activity_id: u64,
        max_chart_size: Option<i64>,
        max_polyline_size: Option<i64>,
    ) -> Result<Value> {
        const METHOD: &str = "getActivityDetails";
        let id = checked_id(METHOD, activity_id)?;
        let (chart, poly) = (
            max_chart_size.map(|v| v.to_string()),
            max_polyline_size.map(|v| v.to_string()),
        );
        self.read(
            METHOD,
            &format!("/activity-service/activity/{id}/details"),
            &[
                ("maxChartSize", chart.as_deref()),
                ("maxPolylineSize", poly.as_deref()),
            ],
        )
        .await
    }

    /// `getActivityPolyline(activityId, maxPoints)`: the GPS track (`geoPolylineDTO`: start and
    /// end point, bounds and the points), or `null` for an activity without GPS. Garmin has no
    /// path for it, so this reads the details with a one-row chart and takes the polyline.
    pub async fn get_activity_polyline(
        &self,
        activity_id: u64,
        max_points: Option<i64>,
    ) -> Result<Value> {
        const METHOD: &str = "getActivityPolyline";
        let id = checked_id(METHOD, activity_id)?;
        let points = max_points.map(|v| v.to_string());
        let details = self
            .read(
                METHOD,
                &format!("/activity-service/activity/{id}/details"),
                &[
                    ("maxChartSize", Some("1")),
                    ("maxPolylineSize", points.as_deref()),
                ],
            )
            .await?;
        Ok(match details {
            Value::Object(mut m) => m.remove("geoPolylineDTO").unwrap_or(Value::Null),
            other => other,
        })
    }

    /// `GET /activity-service/activity/{id}/{part}`, with the id checked first.
    async fn read_activity_part(
        &self,
        method: &'static str,
        activity_id: u64,
        part: &str,
    ) -> Result<Value> {
        let id = checked_id(method, activity_id)?;
        self.read(
            method,
            &format!("/activity-service/activity/{id}/{part}"),
            &[],
        )
        .await
    }

    /// `getActivitySplits(activityId)`: the activity's splits (`lapDTOs`, `eventDTOs`).
    pub async fn get_activity_splits(&self, activity_id: u64) -> Result<Value> {
        self.read_activity_part("getActivitySplits", activity_id, "splits")
            .await
    }

    /// `getActivityTypedSplits(activityId)`: the splits with their kind (interval, run, rest..).
    pub async fn get_activity_typed_splits(&self, activity_id: u64) -> Result<Value> {
        self.read_activity_part("getActivityTypedSplits", activity_id, "typedsplits")
            .await
    }

    /// `getActivityLaps(activityId)`: the laps (`lapDTOs`, `eventDTOs`).
    pub async fn get_activity_laps(&self, activity_id: u64) -> Result<Value> {
        self.read_activity_part("getActivityLaps", activity_id, "laps")
            .await
    }

    /// `getActivitySplitSummaries(activityId)`: the splits summed by kind.
    pub async fn get_activity_split_summaries(&self, activity_id: u64) -> Result<Value> {
        self.read_activity_part("getActivitySplitSummaries", activity_id, "split_summaries")
            .await
    }

    /// `getActivityHrInZones(activityId)`: seconds spent in each heart rate zone.
    pub async fn get_activity_hr_in_zones(&self, activity_id: u64) -> Result<Value> {
        self.read_activity_part("getActivityHrInZones", activity_id, "hrTimeInZones")
            .await
    }

    /// `getActivityPowerInZones(activityId)`: seconds spent in each power zone.
    pub async fn get_activity_power_in_zones(&self, activity_id: u64) -> Result<Value> {
        self.read_activity_part("getActivityPowerInZones", activity_id, "powerTimeInZones")
            .await
    }

    /// `getActivityWeather(activityId)`: the weather at the start of the activity.
    pub async fn get_activity_weather(&self, activity_id: u64) -> Result<Value> {
        self.read_activity_part("getActivityWeather", activity_id, "weather")
            .await
    }

    /// `getActivityGear(activityId)`: the gear (shoes, a bike) used on the activity.
    pub async fn get_activity_gear(&self, activity_id: u64) -> Result<Value> {
        const METHOD: &str = "getActivityGear";
        let id = checked_id(METHOD, activity_id)?.to_string();
        self.read(
            METHOD,
            "/gear-service/gear/filterGear",
            &[("activityId", Some(id.as_str()))],
        )
        .await
    }

    /// `getActivityExerciseSets(activityId)`: the sets of a strength activity.
    pub async fn get_activity_exercise_sets(&self, activity_id: u64) -> Result<Value> {
        self.read_activity_part("getActivityExerciseSets", activity_id, "exerciseSets")
            .await
    }

    /// `getPersonalRecordsForActivity(activityId)`: the personal records set in this activity.
    /// Garmin has no path for it, so this reads the full list of records and keeps the ones
    /// whose `activityId` matches (an empty list when the activity set none).
    pub async fn get_personal_records_for_activity(&self, activity_id: u64) -> Result<Value> {
        const METHOD: &str = "getPersonalRecordsForActivity";
        let id = checked_id(METHOD, activity_id)?;
        let name = self
            .display_name()
            .await
            .map_err(|e| Error::wrapped(METHOD, e))?;
        let records = self
            .read(
                METHOD,
                &format!(
                    "/personalrecord-service/personalrecord/prs/{}",
                    crate::oauth1::encode(&name)
                ),
                &[],
            )
            .await?;
        Ok(match records {
            Value::Array(list) => Value::Array(
                list.into_iter()
                    .filter(|r| r["activityId"].as_u64() == Some(id))
                    .collect(),
            ),
            other => other,
        })
    }

    /// `getActivityTypes()`: every activity type Garmin knows (`typeKey`, `typeId`, parent).
    pub async fn get_activity_types(&self) -> Result<Value> {
        self.read(
            "getActivityTypes",
            "/activity-service/activity/activityTypes",
            &[],
        )
        .await
    }

    /// `getActivityEventTypes()`: the event types an activity can carry (race, training..).
    pub async fn get_activity_event_types(&self) -> Result<Value> {
        self.read(
            "getActivityEventTypes",
            "/activity-service/activity/eventTypes",
            &[],
        )
        .await
    }
}

/// An activity id of `0` is rejected before any request, like `getActivity`.
pub(crate) fn checked_id(method: &'static str, activity_id: u64) -> Result<u64> {
    if activity_id == 0 {
        return Err(Error::in_method(
            method,
            Error::MissingActivityId.to_string(),
        ));
    }
    Ok(activity_id)
}
