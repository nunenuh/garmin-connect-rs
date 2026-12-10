//! Wellness reads that go beyond the JavaScript original (extensions): the daily summary,
//! floors and movement, then the stats series. Paths confirmed against a real account
//! (`docs/endpoints.md`). Like the other extensions they return a [`serde_json::Value`] and
//! wrap every error as `Error in <method>: <message>`.

use crate::client::GarminConnect;
use crate::error::{Error, Result};
use chrono::{DateTime, Utc};
use serde_json::Value;

impl GarminConnect {
    /// The profile's display name, with a failure named under `method`.
    async fn display_name_for(&self, method: &'static str) -> Result<&str> {
        self.display_name().await.map_err(|e| Error::InMethod {
            method,
            message: e.to_string(),
        })
    }

    /// `getUserSummary(date)`: the day's totals (steps, distance, calories, floors, stress,
    /// Body Battery, intensity minutes, sleep and more). No date means today.
    pub async fn get_user_summary(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        const METHOD: &str = "getUserSummary";
        let name = self.display_name_for(METHOD).await?;
        let day = self.date_string(date);
        self.read(
            METHOD,
            &format!("/usersummary-service/usersummary/daily/{name}"),
            &[("calendarDate", Some(day.as_str()))],
        )
        .await
    }

    /// `getFloors(date)`: floors climbed and descended through the day.
    pub async fn get_floors(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        self.read_day(
            "getFloors",
            "/wellness-service/wellness/floorsChartData/daily",
            date,
        )
        .await
    }

    /// `getDailyMovement(date)`: steps and activity level for each interval of the day (a list
    /// of `startGMT`, `endGMT`, `steps`, `primaryActivityLevel`).
    pub async fn get_daily_movement(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        const METHOD: &str = "getDailyMovement";
        let name = self.display_name_for(METHOD).await?;
        let day = self.date_string(date);
        self.read(
            METHOD,
            &format!("/wellness-service/wellness/dailySummaryChart/{name}"),
            &[("date", Some(day.as_str()))],
        )
        .await
    }
}
