//! Wellness reads that go beyond the JavaScript original (extensions): the daily summary,
//! floors and movement, then the stats series. Paths confirmed against a real account
//! (`docs/endpoints.md`). Like the other extensions they return a [`serde_json::Value`] and
//! wrap every error as `Error in <method>: <message>`.

use crate::client::GarminConnect;
use crate::error::{Error, Result};
use chrono::{DateTime, Utc};
use serde_json::{json, Value};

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

    /// `getSleepStats(start, end)`: sleep per night from `start` to `end` (no end means today)
    /// and the averages over them (`individualStats`, `overallStats`).
    pub async fn get_sleep_stats(
        &self,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<Value> {
        self.sleep_stats("getSleepStats", start, end).await
    }

    /// `getSleepScores(start, end)`: the sleep score of each night from `start` to `end`, as a
    /// list of `{calendarDate, sleepScore, sleepScoreQuality}` (`null` for a night without
    /// one). Garmin has no path for it, so this takes them from the sleep stats.
    pub async fn get_sleep_scores(
        &self,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<Value> {
        let stats = self.sleep_stats("getSleepScores", start, end).await?;
        let Value::Object(stats) = stats else {
            return Ok(stats);
        };
        let nights = stats
            .get("individualStats")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default();
        Ok(Value::Array(
            nights
                .iter()
                .map(|night| {
                    let values = &night["values"];
                    json!({
                        "calendarDate": night["calendarDate"],
                        "sleepScore": values["sleepScore"],
                        "sleepScoreQuality": values["sleepScoreQuality"],
                    })
                })
                .collect(),
        ))
    }

    /// `getNaps(date)`: the naps of the day (an empty list when there were none).
    pub async fn get_naps(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        self.read_day("getNaps", "/sleep-service/sleep/naps", date)
            .await
    }

    async fn sleep_stats(
        &self,
        method: &'static str,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<Value> {
        let (from, to) = (self.date_string(Some(start)), self.date_string(end));
        self.read(
            method,
            &format!("/sleep-service/stats/sleep/daily/{from}/{to}"),
            &[],
        )
        .await
    }

    /// `getWeighIns(start, end)`: the weigh-ins from `start` to `end` (no end means today) and
    /// their average (`dateWeightList`, `totalAverage`).
    pub async fn get_weigh_ins(
        &self,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<Value> {
        self.read_range(
            "getWeighIns",
            "/weight-service/weight/dateRange",
            start,
            end,
        )
        .await
    }

    /// `getBodyComposition(start, end)`: the daily weight summaries from `start` to `end` with
    /// every measurement the scale took (body fat, water, bone and muscle mass, ..), `null`
    /// where it took none.
    pub async fn get_body_composition(
        &self,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<Value> {
        let (from, to) = (self.date_string(Some(start)), self.date_string(end));
        self.read(
            "getBodyComposition",
            &format!("/weight-service/weight/range/{from}/{to}"),
            &[("includeAll", Some("true"))],
        )
        .await
    }

    /// `getLatestWeight(date)`: the latest weight on or before the day (no date means today).
    pub async fn get_latest_weight(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        let day = self.date_string(date);
        self.read(
            "getLatestWeight",
            "/weight-service/weight/latest",
            &[("date", Some(day.as_str()))],
        )
        .await
    }

    /// `getBloodPressure(start, end)`: the blood pressure measurements from `start` to `end` (no
    /// end means today), with the category statistics.
    pub async fn get_blood_pressure(
        &self,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<Value> {
        let (from, to) = (self.date_string(Some(start)), self.date_string(end));
        self.read(
            "getBloodPressure",
            &format!("/bloodpressure-service/bloodpressure/range/{from}/{to}"),
            &[("includeAll", Some("true"))],
        )
        .await
    }
}
