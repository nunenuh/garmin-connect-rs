//! The `*_typed` methods: the same requests as the methods that return a
//! [`serde_json::Value`], with the answer read as the struct the original's TypeScript
//! declares (see [`crate::types`]). A response that does not fit is [`Error::Typed`], with
//! the path of the mismatch; a failed request is the same error as before.

use crate::client::GarminConnect;
use crate::error::{Error, Result};
use crate::types::{
    GolfScorecard, GolfSummary, HeartRate, IActivity, ISocialProfile, IUserSettings, IWorkout,
    IWorkoutDetail, SleepData, UpdateWeight, WaterIntake, WeightData,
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
}
