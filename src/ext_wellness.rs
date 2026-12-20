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
#[non_exhaustive]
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
#[non_exhaustive]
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

/// How [`GarminConnect::get_activity_stats`] groups activities in time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum StatsAggregation {
    /// One entry per day.
    Daily,
    /// One entry per week.
    Weekly,
    /// One entry per month.
    Monthly,
    /// One entry per year.
    Yearly,
    /// One entry for the whole span.
    Lifetime,
}

impl StatsAggregation {
    fn name(self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
            Self::Yearly => "yearly",
            Self::Lifetime => "lifetime",
        }
    }
}

impl GarminConnect {
    /// The profile's display name, with a failure named under `method`.
    async fn display_name_for(&self, method: &'static str) -> Result<String> {
        self.display_name()
            .await
            .map_err(|e| Error::wrapped(method, e))
    }

    /// `getUserSummary(date)`: the day's totals (steps, distance, calories, floors, stress,
    /// Body Battery, intensity minutes, sleep and more). No date means today.
    pub async fn get_user_summary(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        const METHOD: &str = "getUserSummary";
        let name = self.display_name_for(METHOD).await?;
        let day = self.date_string(date);
        self.read(
            METHOD,
            &format!(
                "/usersummary-service/usersummary/daily/{}",
                crate::oauth1::encode(&name)
            ),
            &[("calendarDate", Some(day.as_str()))],
        )
        .await
    }

    /// `getSleepDataForUser(date, nonSleepBufferMinutes)`: the day's sleep from the wellness
    /// service, keyed by the display name: GET
    /// `/wellness-service/wellness/dailySleepData/{displayName}?date=&nonSleepBufferMinutes=`.
    /// `non_sleep_buffer_minutes` is how long a waking spell may last inside the night before it
    /// ends the sleep (Garmin Connect's own page sends 60). This is another request than
    /// `get_sleep_data` (the sleep service, no name, no buffer); it returns Garmin's answer as
    /// it is, an empty day included (an empty string), and reads the profile once for the name.
    pub async fn get_sleep_data_for_user(
        &self,
        date: Option<DateTime<Utc>>,
        non_sleep_buffer_minutes: u32,
    ) -> Result<Value> {
        const METHOD: &str = "getSleepDataForUser";
        let name = self.display_name_for(METHOD).await?;
        let day = self.date_string(date);
        let buffer = non_sleep_buffer_minutes.to_string();
        self.read(
            METHOD,
            &format!(
                "/wellness-service/wellness/dailySleepData/{}",
                crate::oauth1::encode(&name)
            ),
            &[
                ("date", Some(day.as_str())),
                ("nonSleepBufferMinutes", Some(buffer.as_str())),
            ],
        )
        .await
    }

    /// `getHeartRateForUser(date)`: the day's heart rate keyed by the display name: GET
    /// `/wellness-service/wellness/dailyHeartRate/{displayName}?date=`. `get_heart_rate` sends
    /// no name, as the original does. This returns Garmin's answer as it is (an empty day is an
    /// empty string) and reads the profile once for the name.
    pub async fn get_heart_rate_for_user(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        const METHOD: &str = "getHeartRateForUser";
        let name = self.display_name_for(METHOD).await?;
        let day = self.date_string(date);
        self.read(
            METHOD,
            &format!(
                "/wellness-service/wellness/dailyHeartRate/{}",
                crate::oauth1::encode(&name)
            ),
            &[("date", Some(day.as_str()))],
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
            &format!(
                "/wellness-service/wellness/dailySummaryChart/{}",
                crate::oauth1::encode(&name)
            ),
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

    /// `getActivityStats(aggregation, start, end, metrics, activityType, groupByActivityType)`:
    /// the activities summed up per period. Each entry is `{date, countOfActivities, stats}`
    /// and `stats.all.<metric>` (or `stats.<type>.<metric>` when grouped by activity type) is
    /// `{count, sum, avg, min, max}`: the totals and the averages. `end` defaults to today.
    /// [`get_activity_stats_metrics`](Self::get_activity_stats_metrics) lists the metrics.
    pub async fn get_activity_stats(
        &self,
        aggregation: StatsAggregation,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
        metrics: &[&str],
        activity_type: Option<&str>,
        group_by_activity_type: bool,
    ) -> Result<Value> {
        let (from, to) = (self.date_string(Some(start)), self.date_string(end));
        self.activity_stats(
            "getActivityStats",
            aggregation,
            &from,
            &to,
            metrics,
            activity_type,
            group_by_activity_type,
        )
        .await
    }

    /// `getLifetimeTotals(metrics, groupByActivityType)`: the totals and averages of every
    /// activity ever recorded, up to today (one entry; see
    /// [`get_activity_stats`](Self::get_activity_stats) for its shape).
    pub async fn get_lifetime_totals(
        &self,
        metrics: &[&str],
        group_by_activity_type: bool,
    ) -> Result<Value> {
        let to = self.date_string(None);
        self.activity_stats(
            "getLifetimeTotals",
            StatsAggregation::Lifetime,
            "1970-01-01",
            &to,
            metrics,
            None,
            group_by_activity_type,
        )
        .await
    }

    /// `getActivityStatsMetrics()`: the metrics each activity type can be summed by.
    pub async fn get_activity_stats_metrics(&self) -> Result<Value> {
        self.read(
            "getActivityStatsMetrics",
            "/fitnessstats-service/activity/availableMetrics",
            &[],
        )
        .await
    }

    /// `getRhrDaily(start, end)`: the resting heart rate of each day from `start` to `end` (no
    /// end means today).
    pub async fn get_rhr_daily(
        &self,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<Value> {
        const METHOD: &str = "getRhrDaily";
        let name = self.display_name_for(METHOD).await?;
        let (from, to) = (self.date_string(Some(start)), self.date_string(end));
        self.read(
            METHOD,
            &format!(
                "/userstats-service/wellness/daily/{}",
                crate::oauth1::encode(&name)
            ),
            &[
                ("fromDate", Some(from.as_str())),
                ("untilDate", Some(to.as_str())),
                ("metricId", Some("60")),
            ],
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn activity_stats(
        &self,
        method: &'static str,
        aggregation: StatsAggregation,
        from: &str,
        to: &str,
        metrics: &[&str],
        activity_type: Option<&str>,
        group_by_activity_type: bool,
    ) -> Result<Value> {
        if metrics.is_empty() {
            return Err(Error::in_method(method, "Missing metric"));
        }
        let mut query = vec![
            ("aggregation", Some(aggregation.name())),
            ("startDate", Some(from)),
            ("endDate", Some(to)),
        ];
        query.extend(metrics.iter().map(|m| ("metric", Some(*m))));
        query.push(("activityType", activity_type));
        query.push((
            "groupByActivityType",
            group_by_activity_type.then_some("true"),
        ));
        self.read(method, "/fitnessstats-service/activity", &query)
            .await
    }
}
