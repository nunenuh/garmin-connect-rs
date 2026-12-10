//! Wellness reads that go beyond the JavaScript original (extensions): the daily summary,
//! floors and movement, then the stats series. Paths confirmed against a real account
//! (`docs/endpoints.md`). Like the other extensions they return a [`serde_json::Value`] and
//! wrap every error as `Error in <method>: <message>`.

use crate::client::GarminConnect;
use crate::error::{Error, Result};
use chrono::{DateTime, Utc};
use serde_json::Value;

/// A series [`GarminConnect::get_daily_stats`] reads, one value (or a few) per day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DailyStat {
    /// Steps and the step goal.
    Steps,
    /// Stress levels.
    Stress,
    /// Hydration intake and goal.
    Hydration,
    /// Moderate and vigorous intensity minutes.
    IntensityMinutes,
    /// Calories.
    Calories,
    /// Floors climbed.
    Floors,
    /// Body Battery.
    BodyBattery,
    /// Sleeping and waking respiration.
    Respiration,
}

impl DailyStat {
    fn segment(self) -> &'static str {
        match self {
            Self::Steps => "steps",
            Self::Stress => "stress",
            Self::Hydration => "hydration",
            Self::IntensityMinutes => "im",
            Self::Calories => "calories",
            Self::Floors => "floors",
            Self::BodyBattery => "bodybattery",
            Self::Respiration => "respiration",
        }
    }
}

/// A series [`GarminConnect::get_weekly_stats`] reads, one entry per week.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeeklyStat {
    /// Steps.
    Steps,
    /// Stress.
    Stress,
    /// Floors climbed.
    Floors,
    /// Calories.
    Calories,
    /// Hydration (Garmin answers an empty list without logged water).
    Hydration,
}

impl WeeklyStat {
    fn segment(self) -> &'static str {
        match self {
            Self::Steps => "steps",
            Self::Stress => "stress",
            Self::Floors => "floors",
            Self::Calories => "calories",
            Self::Hydration => "hydration",
        }
    }
}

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

    /// `getDailyStats(stat, start, end)`: one entry per day from `start` to `end` (no end means
    /// today) for the chosen series.
    pub async fn get_daily_stats(
        &self,
        stat: DailyStat,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<Value> {
        let (from, to) = (self.date_string(Some(start)), self.date_string(end));
        self.read(
            "getDailyStats",
            &format!(
                "/usersummary-service/stats/{}/daily/{from}/{to}",
                stat.segment()
            ),
            &[],
        )
        .await
    }

    /// `getWeeklyStats(stat, end, weeks)`: one entry per week for the `weeks` weeks up to `end`
    /// (no end means today).
    pub async fn get_weekly_stats(
        &self,
        stat: WeeklyStat,
        end: Option<DateTime<Utc>>,
        weeks: u32,
    ) -> Result<Value> {
        let end = self.date_string(end);
        self.read(
            "getWeeklyStats",
            &format!(
                "/usersummary-service/stats/{}/weekly/{end}/{weeks}",
                stat.segment()
            ),
            &[],
        )
        .await
    }

    /// `getWeeklyIntensityMinutes(start, end)`: moderate and vigorous intensity minutes per week
    /// from `start` to `end` (no end means today), with the weekly goal.
    pub async fn get_weekly_intensity_minutes(
        &self,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<Value> {
        let (from, to) = (self.date_string(Some(start)), self.date_string(end));
        self.read(
            "getWeeklyIntensityMinutes",
            &format!("/usersummary-service/stats/im/weekly/{from}/{to}"),
            &[],
        )
        .await
    }

    /// `getMonthlySteps(end, months)`: steps per month for the `months` months up to `end` (no
    /// end means today).
    pub async fn get_monthly_steps(
        &self,
        end: Option<DateTime<Utc>>,
        months: u32,
    ) -> Result<Value> {
        let end = self.date_string(end);
        self.read(
            "getMonthlySteps",
            &format!("/usersummary-service/stats/steps/monthly/{end}/{months}"),
            &[],
        )
        .await
    }
}
