//! Reads that go beyond the JavaScript original, found with `examples/probe.rs` and checked
//! against a real account (`docs/endpoints.md`). They return the answer as a
//! [`serde_json::Value`] and wrap every error as `Error in <method>: <message>`, like the
//! original's own date methods. A day with no data answers with an empty body, which is an empty string (as in the
//! original).

use crate::client::GarminConnect;
use crate::error::{Error, Result};
use chrono::{DateTime, Utc};
use serde_json::Value;

impl GarminConnect {
    /// GET `path` (with `query`) on the API host, wrapping errors under `method`.
    pub(crate) async fn read(
        &self,
        method: &'static str,
        path: &str,
        query: &[(&str, Option<&str>)],
    ) -> Result<Value> {
        let url = self.urls.api_path(path);
        let answer = if query.is_empty() {
            self.client.get(&url).await
        } else {
            self.client.get_with_query(&url, query).await
        };
        answer.map_err(|e| Error::InMethod {
            method,
            message: e.to_string(),
        })
    }

    /// `/{prefix}/{date}`: a read keyed by one calendar day (no date means today).
    pub(crate) async fn read_day(
        &self,
        method: &'static str,
        prefix: &str,
        date: Option<DateTime<Utc>>,
    ) -> Result<Value> {
        let day = self.date_string(date);
        self.read(method, &format!("{prefix}/{day}"), &[]).await
    }

    /// A read keyed by a first and last day (no end means today).
    pub(crate) async fn read_range(
        &self,
        method: &'static str,
        path: &str,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<Value> {
        let (from, to) = (self.date_string(Some(start)), self.date_string(end));
        self.read(
            method,
            path,
            &[
                ("startDate", Some(from.as_str())),
                ("endDate", Some(to.as_str())),
            ],
        )
        .await
    }

    /// `getHrvData(date)`: the night's heart-rate variability.
    pub async fn get_hrv_data(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        self.read_day("getHrvData", "/hrv-service/hrv", date).await
    }

    /// `getStressData(date)`: the day's stress levels (with the Body Battery series).
    pub async fn get_stress_data(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        self.read_day(
            "getStressData",
            "/wellness-service/wellness/dailyStress",
            date,
        )
        .await
    }

    /// `getBodyBattery(start, end)`: the Body Battery reports from `start` to `end`
    /// (no end means today).
    pub async fn get_body_battery(
        &self,
        start: Option<DateTime<Utc>>,
        end: Option<DateTime<Utc>>,
    ) -> Result<Value> {
        let start = start.unwrap_or_else(|| {
            DateTime::from_timestamp_millis(self.clock.now_ms()).unwrap_or_default()
        });
        self.read_range(
            "getBodyBattery",
            "/wellness-service/wellness/bodyBattery/reports/daily",
            start,
            end,
        )
        .await
    }

    /// `getBodyBatteryEvents(date)`: what moved the Body Battery that day.
    pub async fn get_body_battery_events(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        self.read_day(
            "getBodyBatteryEvents",
            "/wellness-service/wellness/bodyBattery/events",
            date,
        )
        .await
    }

    /// `getRespirationData(date)`: the day's breathing rate.
    pub async fn get_respiration_data(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        self.read_day(
            "getRespirationData",
            "/wellness-service/wellness/daily/respiration",
            date,
        )
        .await
    }

    /// `getSpo2Data(date)`: the day's blood-oxygen readings.
    pub async fn get_spo2_data(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        self.read_day("getSpo2Data", "/wellness-service/wellness/daily/spo2", date)
            .await
    }

    /// `getHealthStatus(date)`: the Health Status summary of the day.
    pub async fn get_health_status(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        self.read_day(
            "getHealthStatus",
            "/healthstatus-service/healthstatus/summary",
            date,
        )
        .await
    }

    /// `getTrainingReadiness(date)`: the Training Readiness entries of the day.
    pub async fn get_training_readiness(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        self.read_day(
            "getTrainingReadiness",
            "/metrics-service/metrics/trainingreadiness",
            date,
        )
        .await
    }

    /// `getTrainingStatus(date)`: the aggregated Training Status (status, load balance, VO2 max).
    pub async fn get_training_status(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        self.read_day(
            "getTrainingStatus",
            "/metrics-service/metrics/trainingstatus/aggregated",
            date,
        )
        .await
    }

    /// `getDailyTrainingStatus(date)`: the Training Status per device for the day.
    pub async fn get_daily_training_status(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        self.read_day(
            "getDailyTrainingStatus",
            "/metrics-service/metrics/trainingstatus/daily",
            date,
        )
        .await
    }

    /// `getTrainingLoadBalance(date)`: the latest four-week training load balance.
    pub async fn get_training_load_balance(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        self.read_day(
            "getTrainingLoadBalance",
            "/metrics-service/metrics/trainingloadbalance/latest",
            date,
        )
        .await
    }
}
