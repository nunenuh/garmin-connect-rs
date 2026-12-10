//! The `*_typed` methods: the same requests as the methods that return a
//! [`serde_json::Value`], with the answer read as the struct the original's TypeScript
//! declares (see [`crate::types`]). A response that does not fit is [`Error::Typed`], with
//! the path of the mismatch; a failed request is the same error as before.

use crate::client::GarminConnect;
use crate::error::{Error, Result};
use crate::types::{
    BodyBatteryDay, BodyBatteryEvent, CyclingFtp, DailyTrainingStatus, EnduranceScore, FitnessAge,
    GolfScorecard, GolfSummary, HealthStatus, HeartRate, HeartRateZones, HillScore, HrvData,
    IActivity, ISocialProfile, IUserSettings, IWorkout, IWorkoutDetail, LactateThreshold,
    MaxMetricsLatest, PowerZone, RacePredictions, RespirationData, SleepData, Spo2Data, StressData,
    TrainingLoadBalance, TrainingReadiness, TrainingStatus, UpdateWeight, WaterIntake, WeightData,
};
use crate::workout::Workout;
use chrono::{DateTime, Utc};
use serde::de::DeserializeOwned;
use serde_json::Value;

/// Read `value` as `T`, naming the type and the path on a mismatch.
fn typed<T: DeserializeOwned>(value: Value) -> Result<T> {
    serde_path_to_error::deserialize(value).map_err(|e| Error::Typed {
        ty: std::any::type_name::<T>()
            .rsplit("::")
            .next()
            .unwrap_or_default(),
        path: e.path().to_string(),
        message: e.inner().to_string(),
    })
}

impl GarminConnect {
    /// `getUserSettings()` as an [`IUserSettings`].
    pub async fn get_user_settings_typed(&self) -> Result<IUserSettings> {
        typed(self.get_user_settings().await?)
    }

    /// `getUserProfile()` as an [`ISocialProfile`].
    pub async fn get_user_profile_typed(&self) -> Result<ISocialProfile> {
        typed(self.get_user_profile().await?)
    }

    /// `getActivities(..)` as a list of [`IActivity`].
    pub async fn get_activities_typed(
        &self,
        start: Option<i64>,
        limit: Option<i64>,
        activity_type: Option<&str>,
        sub_activity_type: Option<&str>,
    ) -> Result<Vec<IActivity>> {
        typed(
            self.get_activities(start, limit, activity_type, sub_activity_type)
                .await?,
        )
    }

    /// `getActivity(..)` as an [`IActivity`].
    pub async fn get_activity_typed(&self, activity_id: u64) -> Result<IActivity> {
        typed(self.get_activity(activity_id).await?)
    }

    /// `getWorkouts(..)` as a list of [`IWorkout`].
    pub async fn get_workouts_typed(
        &self,
        start: Option<i64>,
        limit: Option<i64>,
    ) -> Result<Vec<IWorkout>> {
        typed(self.get_workouts(start, limit).await?)
    }

    /// `getWorkoutDetail(..)` as an [`IWorkoutDetail`].
    pub async fn get_workout_detail_typed(&self, workout_id: &str) -> Result<IWorkoutDetail> {
        typed(self.get_workout_detail(workout_id).await?)
    }

    /// `addWorkout(..)` as an [`IWorkoutDetail`].
    pub async fn add_workout_typed(&self, workout: &Workout) -> Result<IWorkoutDetail> {
        typed(self.add_workout(workout).await?)
    }

    /// `addRunningWorkout(..)` as an [`IWorkoutDetail`].
    pub async fn add_running_workout_typed(
        &self,
        name: &str,
        meters: f64,
        description: &str,
    ) -> Result<IWorkoutDetail> {
        typed(self.add_running_workout(name, meters, description).await?)
    }

    /// `getSleepData(..)` as a [`SleepData`].
    pub async fn get_sleep_data_typed(&self, date: Option<DateTime<Utc>>) -> Result<SleepData> {
        typed(self.get_sleep_data(date).await?)
    }

    /// `getDailyWeightData(..)` as a [`WeightData`].
    pub async fn get_daily_weight_data_typed(
        &self,
        date: Option<DateTime<Utc>>,
    ) -> Result<WeightData> {
        typed(self.get_daily_weight_data(date).await?)
    }

    /// `updateWeight(..)` as an [`UpdateWeight`].
    pub async fn update_weight_typed(
        &self,
        date: Option<DateTime<Utc>>,
        lbs: f64,
        timezone: &str,
    ) -> Result<UpdateWeight> {
        typed(self.update_weight(date, lbs, timezone).await?)
    }

    /// `updateHydrationLogOunces(..)` as a [`WaterIntake`].
    pub async fn update_hydration_log_ounces_typed(
        &self,
        date: Option<DateTime<Utc>>,
        oz: f64,
    ) -> Result<WaterIntake> {
        typed(self.update_hydration_log_ounces(date, oz).await?)
    }

    /// `getGolfSummary()` as a [`GolfSummary`].
    pub async fn get_golf_summary_typed(&self) -> Result<GolfSummary> {
        typed(self.get_golf_summary().await?)
    }

    /// `getGolfScorecard(..)` as a [`GolfScorecard`].
    pub async fn get_golf_scorecard_typed(&self, scorecard_id: i64) -> Result<GolfScorecard> {
        typed(self.get_golf_scorecard(scorecard_id).await?)
    }

    /// `getHeartRate(..)` as a [`HeartRate`].
    pub async fn get_heart_rate_typed(&self, date: Option<DateTime<Utc>>) -> Result<HeartRate> {
        typed(self.get_heart_rate(date).await?)
    }

    // The metrics reads (extensions): each is the `Value` method read as a struct whose shape
    // was recorded from a real account (`tools/gen_shapes.mjs`).

    /// `get_hrv_data(..)` as [`HrvData`]: HRV for a day.
    pub async fn get_hrv_data_typed(&self, date: Option<DateTime<Utc>>) -> Result<HrvData> {
        typed(self.get_hrv_data(date).await?)
    }

    /// `get_stress_data(..)` as [`StressData`]: stress for a day.
    pub async fn get_stress_data_typed(&self, date: Option<DateTime<Utc>>) -> Result<StressData> {
        typed(self.get_stress_data(date).await?)
    }

    /// `get_body_battery(..)` as a list of [`BodyBatteryDay`]: Body Battery reports over a span.
    pub async fn get_body_battery_typed(
        &self,
        start: Option<DateTime<Utc>>,
        end: Option<DateTime<Utc>>,
    ) -> Result<Vec<BodyBatteryDay>> {
        typed(self.get_body_battery(start, end).await?)
    }

    /// `get_body_battery_events(..)` as a list of [`BodyBatteryEvent`]: what moved the Body Battery.
    pub async fn get_body_battery_events_typed(
        &self,
        date: Option<DateTime<Utc>>,
    ) -> Result<Vec<BodyBatteryEvent>> {
        typed(self.get_body_battery_events(date).await?)
    }

    /// `get_respiration_data(..)` as [`RespirationData`]: respiration for a day.
    pub async fn get_respiration_data_typed(
        &self,
        date: Option<DateTime<Utc>>,
    ) -> Result<RespirationData> {
        typed(self.get_respiration_data(date).await?)
    }

    /// `get_spo2_data(..)` as [`Spo2Data`]: pulse oximetry for a day.
    pub async fn get_spo2_data_typed(&self, date: Option<DateTime<Utc>>) -> Result<Spo2Data> {
        typed(self.get_spo2_data(date).await?)
    }

    /// `get_health_status(..)` as [`HealthStatus`]: the health status summary.
    pub async fn get_health_status_typed(
        &self,
        date: Option<DateTime<Utc>>,
    ) -> Result<HealthStatus> {
        typed(self.get_health_status(date).await?)
    }

    /// `get_training_readiness(..)` as a list of [`TrainingReadiness`]: training readiness.
    pub async fn get_training_readiness_typed(
        &self,
        date: Option<DateTime<Utc>>,
    ) -> Result<Vec<TrainingReadiness>> {
        typed(self.get_training_readiness(date).await?)
    }

    /// `get_training_status(..)` as [`TrainingStatus`]: the aggregated training status.
    pub async fn get_training_status_typed(
        &self,
        date: Option<DateTime<Utc>>,
    ) -> Result<TrainingStatus> {
        typed(self.get_training_status(date).await?)
    }

    /// `get_daily_training_status(..)` as [`DailyTrainingStatus`]: the daily training status.
    pub async fn get_daily_training_status_typed(
        &self,
        date: Option<DateTime<Utc>>,
    ) -> Result<DailyTrainingStatus> {
        typed(self.get_daily_training_status(date).await?)
    }

    /// `get_training_load_balance(..)` as [`TrainingLoadBalance`]: the training load balance.
    pub async fn get_training_load_balance_typed(
        &self,
        date: Option<DateTime<Utc>>,
    ) -> Result<TrainingLoadBalance> {
        typed(self.get_training_load_balance(date).await?)
    }

    /// `get_max_metrics_latest(..)` as [`MaxMetricsLatest`]: the latest VO2 max and related metrics.
    pub async fn get_max_metrics_latest_typed(
        &self,
        date: Option<DateTime<Utc>>,
    ) -> Result<MaxMetricsLatest> {
        typed(self.get_max_metrics_latest(date).await?)
    }

    /// `get_race_predictions(..)` as [`RacePredictions`]: the race predictions.
    pub async fn get_race_predictions_typed(&self) -> Result<RacePredictions> {
        typed(self.get_race_predictions().await?)
    }

    /// `get_endurance_score(..)` as [`EnduranceScore`]: the Endurance Score over a span.
    pub async fn get_endurance_score_typed(
        &self,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<EnduranceScore> {
        typed(self.get_endurance_score(start, end).await?)
    }

    /// `get_hill_score(..)` as [`HillScore`]: the Hill Score over a span.
    pub async fn get_hill_score_typed(
        &self,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<HillScore> {
        typed(self.get_hill_score(start, end).await?)
    }

    /// `get_fitness_age(..)` as [`FitnessAge`]: the fitness age.
    pub async fn get_fitness_age_typed(&self, date: Option<DateTime<Utc>>) -> Result<FitnessAge> {
        typed(self.get_fitness_age(date).await?)
    }

    /// `get_heart_rate_zones(..)` as a list of [`HeartRateZones`]: the heart rate zones.
    pub async fn get_heart_rate_zones_typed(&self) -> Result<Vec<HeartRateZones>> {
        typed(self.get_heart_rate_zones().await?)
    }

    /// `get_power_zones(..)` as a list of [`PowerZone`]: the power zones.
    pub async fn get_power_zones_typed(&self) -> Result<Vec<PowerZone>> {
        typed(self.get_power_zones().await?)
    }

    /// `get_cycling_ftp(..)` as [`CyclingFtp`]: the cycling functional threshold power.
    pub async fn get_cycling_ftp_typed(&self) -> Result<CyclingFtp> {
        typed(self.get_cycling_ftp().await?)
    }

    /// `get_lactate_threshold(..)` as a list of [`LactateThreshold`]: the lactate threshold.
    pub async fn get_lactate_threshold_typed(&self) -> Result<Vec<LactateThreshold>> {
        typed(self.get_lactate_threshold().await?)
    }
}
