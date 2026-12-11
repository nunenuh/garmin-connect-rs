//! The `*_typed` methods: the same requests as the methods that return a
//! [`serde_json::Value`], with the answer read as the struct the original's TypeScript
//! declares (see [`crate::types`]). A response that does not fit is [`Error::Typed`], with
//! the path of the mismatch; a failed request is the same error as before.

use crate::client::GarminConnect;
use crate::error::{Error, Result};
use crate::types::{
    ActivityDetails, ActivityDetailsGeoPolylineDTO, ActivityEventType, ActivityExerciseSets,
    ActivityGear, ActivityLaps, ActivitySplitSummaries, ActivitySummary, ActivityType,
    ActivityTypedSplits, ActivityWeather, ActivityZoneTime, AdjacentActivities, BodyBatteryDay,
    BodyBatteryEvent, CyclingFtp, DailyTrainingStatus, EnduranceScore, FitnessAge, GolfScorecard,
    GolfSummary, HealthStatus, HeartRate, HeartRateZones, HillScore, HrvData, IActivity,
    ISocialProfile, IUserSettings, IWorkout, IWorkoutDetail, LactateThreshold, MaxMetricsLatest,
    PersonalRecord, PowerZone, RacePredictions, RespirationData, SleepData, Spo2Data, StressData,
    TrainingLoadBalance, TrainingReadiness, TrainingStatus, UpdateWeight, WaterIntake, WeightData,
};
use crate::types::{
    ActivityStatsEntry, BloodPressure, BodyComposition, DailyStatEntry, FloorsData, LatestWeight,
    MovementInterval, RhrDaily, SleepScore, SleepStats, UserSummary, WeeklyStatEntry, WeighIns,
};
use crate::types::{
    Badge, BadgeChallenge, CalendarMonth, CalendarWeek, CalendarYear, Course, Device,
    DeviceSettings, DeviceSyncStatus, FoodLogs, GearActivityType, GearStats, LastUsedDevice, Meals,
    MenstrualCalendar, TrainingPlans,
};
use crate::workout::Workout;
use crate::{ActivityFilters, DailyStat, StatsAggregation, WeeklyStat};
use chrono::{DateTime, Utc};
use serde::de::DeserializeOwned;
use serde_json::Value;

/// `alloc::vec::Vec<garmin_connect::types::ActivityGear>` as `Vec<ActivityGear>`: every path
/// in a type name is cut to its last part.
fn short_type_name(full: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        out.push_str(word.rsplit("::").next().unwrap_or_default());
        word.clear();
    };
    for c in full.chars() {
        if c.is_alphanumeric() || c == '_' || c == ':' {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// Read `value` as `T`, naming the type and the path on a mismatch.
fn typed<T: DeserializeOwned>(value: Value) -> Result<T> {
    serde_path_to_error::deserialize(value).map_err(|e| Error::Typed {
        ty: short_type_name(std::any::type_name::<T>()),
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

    // The activity reads (extensions), read as structs whose shapes were recorded from a real
    // account (`tools/gen_shapes.mjs`).

    /// `search_activities(..)` as a list of [`ActivitySummary`]: one page of the activity list.
    pub async fn search_activities_typed(
        &self,
        start: i64,
        limit: i64,
        filters: &ActivityFilters,
    ) -> Result<Vec<ActivitySummary>> {
        typed(self.search_activities(start, limit, filters).await?)
    }

    /// `get_adjacent_activities(..)` as [`AdjacentActivities`]: the previous and next activity.
    pub async fn get_adjacent_activities_typed(
        &self,
        activity_id: u64,
    ) -> Result<AdjacentActivities> {
        typed(self.get_adjacent_activities(activity_id).await?)
    }

    /// `get_activity_details(..)` as [`ActivityDetails`]: the metric series and polyline.
    pub async fn get_activity_details_typed(
        &self,
        activity_id: u64,
        max_chart_size: Option<i64>,
        max_polyline_size: Option<i64>,
    ) -> Result<ActivityDetails> {
        typed(
            self.get_activity_details(activity_id, max_chart_size, max_polyline_size)
                .await?,
        )
    }

    /// `get_activity_polyline(..)` as an optional [`ActivityDetailsGeoPolylineDTO`]: the GPS track (`None` without GPS).
    pub async fn get_activity_polyline_typed(
        &self,
        activity_id: u64,
        max_points: Option<i64>,
    ) -> Result<Option<ActivityDetailsGeoPolylineDTO>> {
        typed(self.get_activity_polyline(activity_id, max_points).await?)
    }

    /// `get_activity_splits(..)` as [`ActivityLaps`]: the splits (same shape as the laps).
    pub async fn get_activity_splits_typed(&self, activity_id: u64) -> Result<ActivityLaps> {
        typed(self.get_activity_splits(activity_id).await?)
    }

    /// `get_activity_typed_splits(..)` as [`ActivityTypedSplits`]: the splits by kind.
    pub async fn get_activity_typed_splits_typed(
        &self,
        activity_id: u64,
    ) -> Result<ActivityTypedSplits> {
        typed(self.get_activity_typed_splits(activity_id).await?)
    }

    /// `get_activity_laps(..)` as [`ActivityLaps`]: the laps.
    pub async fn get_activity_laps_typed(&self, activity_id: u64) -> Result<ActivityLaps> {
        typed(self.get_activity_laps(activity_id).await?)
    }

    /// `get_activity_split_summaries(..)` as [`ActivitySplitSummaries`]: the split summaries.
    pub async fn get_activity_split_summaries_typed(
        &self,
        activity_id: u64,
    ) -> Result<ActivitySplitSummaries> {
        typed(self.get_activity_split_summaries(activity_id).await?)
    }

    /// `get_activity_hr_in_zones(..)` as a list of [`ActivityZoneTime`]: time in each heart rate zone.
    pub async fn get_activity_hr_in_zones_typed(
        &self,
        activity_id: u64,
    ) -> Result<Vec<ActivityZoneTime>> {
        typed(self.get_activity_hr_in_zones(activity_id).await?)
    }

    /// `get_activity_power_in_zones(..)` as a list of [`ActivityZoneTime`]: time in each power zone.
    pub async fn get_activity_power_in_zones_typed(
        &self,
        activity_id: u64,
    ) -> Result<Vec<ActivityZoneTime>> {
        typed(self.get_activity_power_in_zones(activity_id).await?)
    }

    /// `get_activity_weather(..)` as [`ActivityWeather`]: the weather at the start.
    pub async fn get_activity_weather_typed(&self, activity_id: u64) -> Result<ActivityWeather> {
        typed(self.get_activity_weather(activity_id).await?)
    }

    /// `get_activity_gear(..)` as a list of [`ActivityGear`]: the gear used.
    pub async fn get_activity_gear_typed(&self, activity_id: u64) -> Result<Vec<ActivityGear>> {
        typed(self.get_activity_gear(activity_id).await?)
    }

    /// `get_activity_exercise_sets(..)` as [`ActivityExerciseSets`]: the sets of a strength activity.
    pub async fn get_activity_exercise_sets_typed(
        &self,
        activity_id: u64,
    ) -> Result<ActivityExerciseSets> {
        typed(self.get_activity_exercise_sets(activity_id).await?)
    }

    /// `get_personal_records_for_activity(..)` as a list of [`PersonalRecord`]: the records set in the activity.
    pub async fn get_personal_records_for_activity_typed(
        &self,
        activity_id: u64,
    ) -> Result<Vec<PersonalRecord>> {
        typed(self.get_personal_records_for_activity(activity_id).await?)
    }

    /// `get_activity_types(..)` as a list of [`ActivityType`]: the activity types.
    pub async fn get_activity_types_typed(&self) -> Result<Vec<ActivityType>> {
        typed(self.get_activity_types().await?)
    }

    /// `get_activity_event_types(..)` as a list of [`ActivityEventType`]: the event types.
    pub async fn get_activity_event_types_typed(&self) -> Result<Vec<ActivityEventType>> {
        typed(self.get_activity_event_types().await?)
    }

    // The wellness reads (extensions), read as structs whose shapes were recorded from a real
    // account (`tools/gen_shapes.mjs`). `get_naps` (an empty list when there are none) and
    // `get_activity_stats_metrics` (a map) have no typed form.

    /// `get_user_summary(..)` as [`UserSummary`]: the day's totals.
    pub async fn get_user_summary_typed(&self, date: Option<DateTime<Utc>>) -> Result<UserSummary> {
        typed(self.get_user_summary(date).await?)
    }

    /// `get_floors(..)` as [`FloorsData`]: floors climbed.
    pub async fn get_floors_typed(&self, date: Option<DateTime<Utc>>) -> Result<FloorsData> {
        typed(self.get_floors(date).await?)
    }

    /// `get_daily_movement(..)` as a list of [`MovementInterval`]: steps per interval.
    pub async fn get_daily_movement_typed(
        &self,
        date: Option<DateTime<Utc>>,
    ) -> Result<Vec<MovementInterval>> {
        typed(self.get_daily_movement(date).await?)
    }

    /// `get_daily_stats(..)` as a list of [`DailyStatEntry`]: one entry per day for a series.
    pub async fn get_daily_stats_typed(
        &self,
        stat: DailyStat,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<Vec<DailyStatEntry>> {
        typed(self.get_daily_stats(stat, start, end).await?)
    }

    /// `get_weekly_stats(..)` as a list of [`WeeklyStatEntry`]: one entry per week.
    pub async fn get_weekly_stats_typed(
        &self,
        stat: WeeklyStat,
        end: Option<DateTime<Utc>>,
        weeks: u32,
    ) -> Result<Vec<WeeklyStatEntry>> {
        typed(self.get_weekly_stats(stat, end, weeks).await?)
    }

    /// `get_weekly_intensity_minutes(..)` as a list of [`WeeklyStatEntry`]: intensity minutes per week.
    pub async fn get_weekly_intensity_minutes_typed(
        &self,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<Vec<WeeklyStatEntry>> {
        typed(self.get_weekly_intensity_minutes(start, end).await?)
    }

    /// `get_monthly_steps(..)` as a list of [`WeeklyStatEntry`]: steps per month.
    pub async fn get_monthly_steps_typed(
        &self,
        end: Option<DateTime<Utc>>,
        months: u32,
    ) -> Result<Vec<WeeklyStatEntry>> {
        typed(self.get_monthly_steps(end, months).await?)
    }

    /// `get_sleep_stats(..)` as [`SleepStats`]: sleep per night with averages.
    pub async fn get_sleep_stats_typed(
        &self,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<SleepStats> {
        typed(self.get_sleep_stats(start, end).await?)
    }

    /// `get_sleep_scores(..)` as a list of [`SleepScore`]: the score of each night.
    pub async fn get_sleep_scores_typed(
        &self,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<Vec<SleepScore>> {
        typed(self.get_sleep_scores(start, end).await?)
    }

    /// `get_weigh_ins(..)` as [`WeighIns`]: weigh-ins over a range.
    pub async fn get_weigh_ins_typed(
        &self,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<WeighIns> {
        typed(self.get_weigh_ins(start, end).await?)
    }

    /// `get_body_composition(..)` as [`BodyComposition`]: daily weight summaries with body composition.
    pub async fn get_body_composition_typed(
        &self,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<BodyComposition> {
        typed(self.get_body_composition(start, end).await?)
    }

    /// `get_latest_weight(..)` as [`LatestWeight`]: the latest weight.
    pub async fn get_latest_weight_typed(
        &self,
        date: Option<DateTime<Utc>>,
    ) -> Result<LatestWeight> {
        typed(self.get_latest_weight(date).await?)
    }

    /// `get_blood_pressure(..)` as [`BloodPressure`]: blood pressure measurements.
    pub async fn get_blood_pressure_typed(
        &self,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<BloodPressure> {
        typed(self.get_blood_pressure(start, end).await?)
    }

    /// `get_activity_stats(..)` as a list of [`ActivityStatsEntry`]: activity totals and averages per period.
    #[allow(clippy::too_many_arguments)]
    pub async fn get_activity_stats_typed(
        &self,
        aggregation: StatsAggregation,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
        metrics: &[&str],
        activity_type: Option<&str>,
        group_by_activity_type: bool,
    ) -> Result<Vec<ActivityStatsEntry>> {
        typed(
            self.get_activity_stats(
                aggregation,
                start,
                end,
                metrics,
                activity_type,
                group_by_activity_type,
            )
            .await?,
        )
    }

    /// `get_lifetime_totals(..)` as a list of [`ActivityStatsEntry`]: the lifetime totals and averages.
    pub async fn get_lifetime_totals_typed(
        &self,
        metrics: &[&str],
        group_by_activity_type: bool,
    ) -> Result<Vec<ActivityStatsEntry>> {
        typed(
            self.get_lifetime_totals(metrics, group_by_activity_type)
                .await?,
        )
    }

    /// `get_rhr_daily(..)` as [`RhrDaily`]: the resting heart rate per day.
    pub async fn get_rhr_daily_typed(
        &self,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<RhrDaily> {
        typed(self.get_rhr_daily(start, end).await?)
    }

    /// `get_gear_list()` as a list of [`ActivityGear`]: the gear on the account.
    pub async fn get_gear_list_typed(&self) -> Result<Vec<ActivityGear>> {
        typed(self.get_gear_list().await?)
    }

    /// `get_gear_details(..)` as an [`ActivityGear`]: one piece of gear.
    pub async fn get_gear_details_typed(&self, uuid: &str) -> Result<ActivityGear> {
        typed(self.get_gear_details(uuid).await?)
    }

    /// `get_gear_stats(..)` as [`GearStats`]: the totals of one piece of gear.
    pub async fn get_gear_stats_typed(&self, uuid: &str) -> Result<GearStats> {
        typed(self.get_gear_stats(uuid).await?)
    }

    /// `get_gear_defaults()` as a list of [`GearActivityType`]: the default gear per activity type.
    pub async fn get_gear_defaults_typed(&self) -> Result<Vec<GearActivityType>> {
        typed(self.get_gear_defaults().await?)
    }

    /// `get_gear_activities(..)` as a list of [`ActivitySummary`]: the activities that used a piece of gear.
    pub async fn get_gear_activities_typed(
        &self,
        uuid: &str,
        start: i64,
        limit: i64,
    ) -> Result<Vec<ActivitySummary>> {
        typed(self.get_gear_activities(uuid, start, limit).await?)
    }

    /// `get_devices()` as a list of [`Device`]: the registered devices.
    pub async fn get_devices_typed(&self) -> Result<Vec<Device>> {
        typed(self.get_devices().await?)
    }

    /// `get_device(..)` as a [`Device`]: one registered device.
    pub async fn get_device_typed(&self, device_id: u64) -> Result<Device> {
        typed(self.get_device(device_id).await?)
    }

    /// `get_device_settings(..)` as [`DeviceSettings`]: the settings of a device.
    pub async fn get_device_settings_typed(&self, device_id: u64) -> Result<DeviceSettings> {
        typed(self.get_device_settings(device_id).await?)
    }

    /// `get_device_sync_status(..)` as [`DeviceSyncStatus`]: the last download and upload of a device.
    pub async fn get_device_sync_status_typed(&self, device_id: u64) -> Result<DeviceSyncStatus> {
        typed(self.get_device_sync_status(device_id).await?)
    }

    /// `get_last_used_device()` as [`LastUsedDevice`]: the device used last.
    pub async fn get_last_used_device_typed(&self) -> Result<LastUsedDevice> {
        typed(self.get_last_used_device().await?)
    }

    /// `get_personal_records()` as a list of [`PersonalRecord`]: the account's records.
    pub async fn get_personal_records_typed(&self) -> Result<Vec<PersonalRecord>> {
        typed(self.get_personal_records().await?)
    }

    /// `get_earned_badges()` as a list of [`Badge`]: the badges earned.
    pub async fn get_earned_badges_typed(&self) -> Result<Vec<Badge>> {
        typed(self.get_earned_badges().await?)
    }

    /// `get_available_badges(..)` as a list of [`Badge`]: the badges that can be earned.
    pub async fn get_available_badges_typed(&self, include_exclusive: bool) -> Result<Vec<Badge>> {
        typed(self.get_available_badges(include_exclusive).await?)
    }

    /// `get_available_badge_challenges(..)` as a list of [`BadgeChallenge`].
    pub async fn get_available_badge_challenges_typed(
        &self,
        start: i64,
        limit: i64,
    ) -> Result<Vec<BadgeChallenge>> {
        typed(self.get_available_badge_challenges(start, limit).await?)
    }

    /// `get_available_virtual_challenges(..)` as a list of [`BadgeChallenge`].
    pub async fn get_available_virtual_challenges_typed(
        &self,
        start: i64,
        limit: i64,
    ) -> Result<Vec<BadgeChallenge>> {
        typed(self.get_available_virtual_challenges(start, limit).await?)
    }

    /// `get_calendar_year(..)` as a [`CalendarYear`].
    pub async fn get_calendar_year_typed(&self, year: i32) -> Result<CalendarYear> {
        typed(self.get_calendar_year(year).await?)
    }

    /// `get_calendar_month(..)` as a [`CalendarMonth`].
    pub async fn get_calendar_month_typed(&self, year: i32, month: u32) -> Result<CalendarMonth> {
        typed(self.get_calendar_month(year, month).await?)
    }

    /// `get_calendar_week(..)` as a [`CalendarWeek`].
    pub async fn get_calendar_week_typed(
        &self,
        year: i32,
        month: u32,
        day: u32,
        monday_start: bool,
    ) -> Result<CalendarWeek> {
        typed(
            self.get_calendar_week(year, month, day, monday_start)
                .await?,
        )
    }

    /// `get_training_plans(..)` as [`TrainingPlans`].
    pub async fn get_training_plans_typed(&self, start: i64, limit: i64) -> Result<TrainingPlans> {
        typed(self.get_training_plans(start, limit).await?)
    }

    /// `get_courses()` as a list of [`Course`]: the account's courses.
    pub async fn get_courses_typed(&self) -> Result<Vec<Course>> {
        typed(self.get_courses().await?)
    }

    /// `get_menstrual_calendar(..)` as a [`MenstrualCalendar`].
    pub async fn get_menstrual_calendar_typed(
        &self,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<MenstrualCalendar> {
        typed(self.get_menstrual_calendar(start, end).await?)
    }

    /// `get_food_logs(..)` as [`FoodLogs`]: the foods logged on a day.
    pub async fn get_food_logs_typed(&self, date: Option<DateTime<Utc>>) -> Result<FoodLogs> {
        typed(self.get_food_logs(date).await?)
    }

    /// `get_meals(..)` as [`Meals`]: the meals of a day.
    pub async fn get_meals_typed(&self, date: Option<DateTime<Utc>>) -> Result<Meals> {
        typed(self.get_meals(date).await?)
    }
}
