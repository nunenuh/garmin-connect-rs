//! Reads of the account's own objects that go beyond the JavaScript original (extensions):
//! gear, then (in later steps) devices, personal records, badges, goals and more. Paths
//! confirmed against a real account (`docs/endpoints.md`). Like the other extensions they
//! return a [`serde_json::Value`] and wrap every error as `Error in <method>: <message>`.

use crate::client::GarminConnect;
use crate::error::{Error, Result};
use crate::ext_args::{checked_id, checked_page, checked_uuid, invalid};
use chrono::{DateTime, Utc};
use serde_json::Value;

/// A name or id that goes into a path must be one path segment of letters, digits and `-`
/// (Garmin's UUIDs are): nothing else can reach another path or add a query.
fn checked_segment(method: &'static str, what: &'static str, value: &str) -> Result<()> {
    let message = if value.is_empty() {
        format!("Missing {what}")
    } else if value.len() > 64 || !value.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        format!("Invalid {what}")
    } else {
        return Ok(());
    };
    Err(Error::in_method(method, message))
}

/// A number that goes into a path must be in range: a month of 13 would otherwise reach Garmin.
fn checked_range(
    method: &'static str,
    what: &'static str,
    value: i64,
    min: i64,
    max: i64,
) -> Result<()> {
    if (min..=max).contains(&value) {
        return Ok(());
    }
    Err(Error::in_method(method, format!("Invalid {what}")))
}

/// Which goals [`GarminConnect::get_goals`] lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum GoalStatus {
    /// Goals running now.
    Active,
    /// Goals that have not started.
    Future,
    /// Goals that ended.
    Past,
}

impl GoalStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Future => "future",
            Self::Past => "past",
        }
    }
}

/// A device id of 0 is the one a missing id parses to; refuse it before a request.
fn checked_device(method: &'static str, device_id: u64) -> Result<u64> {
    if device_id == 0 {
        return Err(Error::in_method(method, "Missing deviceId".to_owned()));
    }
    Ok(device_id)
}

impl GarminConnect {
    /// The profile's `profileId`, read once with `getUserProfile` and kept. Gear is keyed by it.
    async fn profile_id_for(&self, method: &'static str) -> Result<String> {
        self.profile_id()
            .await
            .map_err(|e| Error::wrapped(method, e))
    }

    /// `getGearList()`: all gear (shoes, bikes and more) with its make, model, status and
    /// dates. Each entry's `uuid` is what the other gear reads take.
    pub async fn get_gear_list(&self) -> Result<Value> {
        const METHOD: &str = "getGearList";
        let id = self.profile_id_for(METHOD).await?;
        self.read(
            METHOD,
            "/gear-service/gear/filterGear",
            &[("userProfilePk", Some(id.as_str()))],
        )
        .await
    }

    /// `getGearDefaults()`: which gear is the default for each activity type.
    pub async fn get_gear_defaults(&self) -> Result<Value> {
        const METHOD: &str = "getGearDefaults";
        let id = self.profile_id_for(METHOD).await?;
        self.read(
            METHOD,
            &format!("/gear-service/gear/user/{id}/activityTypes"),
            &[],
        )
        .await
    }

    /// `getGearDetails(uuid)`: one piece of gear.
    pub async fn get_gear_details(&self, uuid: &str) -> Result<Value> {
        const METHOD: &str = "getGearDetails";
        checked_segment(METHOD, "gearUuid", uuid)?;
        self.read(METHOD, &format!("/gear-service/gear/{uuid}"), &[])
            .await
    }

    /// `getGearStats(uuid)`: the activities and distance logged with a piece of gear.
    pub async fn get_gear_stats(&self, uuid: &str) -> Result<Value> {
        const METHOD: &str = "getGearStats";
        checked_segment(METHOD, "gearUuid", uuid)?;
        self.read(METHOD, &format!("/gear-service/gear/stats/{uuid}"), &[])
            .await
    }

    /// `getGearActivities(uuid, start, limit)`: one page of the activities that used a piece of
    /// gear. Page by raising `start` by `limit`.
    pub async fn get_gear_activities(&self, uuid: &str, start: i64, limit: i64) -> Result<Value> {
        const METHOD: &str = "getGearActivities";
        checked_segment(METHOD, "gearUuid", uuid)?;
        checked_page(METHOD, start, limit)?;
        let (start, limit) = (start.to_string(), limit.to_string());
        self.read(
            METHOD,
            &format!("/activitylist-service/activities/{uuid}/gear"),
            &[
                ("start", Some(start.as_str())),
                ("limit", Some(limit.as_str())),
            ],
        )
        .await
    }

    /// `getDevices()`: the devices registered to the account, with their capabilities. Each
    /// entry's `deviceId` is what the other device reads take.
    pub async fn get_devices(&self) -> Result<Value> {
        self.read(
            "getDevices",
            "/device-service/deviceregistration/devices",
            &[],
        )
        .await
    }

    /// `getDevice(id)`: one registered device.
    pub async fn get_device(&self, device_id: u64) -> Result<Value> {
        const METHOD: &str = "getDevice";
        let id = checked_device(METHOD, device_id)?;
        self.read(
            METHOD,
            &format!("/device-service/deviceregistration/devices/{id}"),
            &[],
        )
        .await
    }

    /// `getDeviceSettings(id)`: a device's settings (alarms, units, activity tracking and more).
    pub async fn get_device_settings(&self, device_id: u64) -> Result<Value> {
        const METHOD: &str = "getDeviceSettings";
        let id = checked_device(METHOD, device_id)?;
        self.read(
            METHOD,
            &format!("/device-service/deviceservice/device-info/settings/{id}"),
            &[],
        )
        .await
    }

    /// `getDeviceSyncStatus(id)`: when a device last uploaded and downloaded.
    pub async fn get_device_sync_status(&self, device_id: u64) -> Result<Value> {
        const METHOD: &str = "getDeviceSyncStatus";
        let id = checked_device(METHOD, device_id)?;
        self.read(
            METHOD,
            &format!("/device-service/deviceservice/user-device/{id}"),
            &[],
        )
        .await
    }

    /// `getLastUsedDevice()`: the device that last uploaded.
    pub async fn get_last_used_device(&self) -> Result<Value> {
        self.read(
            "getLastUsedDevice",
            "/device-service/deviceservice/mylastused",
            &[],
        )
        .await
    }

    /// `getPrimaryTrainingDevice()`: the primary training device, and the wearable, registered
    /// and training-status-only devices.
    pub async fn get_primary_training_device(&self) -> Result<Value> {
        self.read(
            "getPrimaryTrainingDevice",
            "/web-gateway/device-info/primary-training-device",
            &[],
        )
        .await
    }

    /// `getDeviceSolar(id, start, end)`: a solar device's days from `start` to `end` (no end
    /// means today): `DailySleeps`, `deviceSolarInput`, `listOfAllActivities`.
    pub async fn get_device_solar(
        &self,
        device_id: u64,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<Value> {
        const METHOD: &str = "getDeviceSolar";
        let id = checked_device(METHOD, device_id)?;
        let (from, to) = (self.date_string(Some(start)), self.date_string(end));
        self.read(METHOD, &format!("/web-gateway/solar/{id}/{from}/{to}"), &[])
            .await
    }

    /// `getPersonalRecords()`: the account's personal records (fastest 1 km, longest run and
    /// so on), each with the activity that set it (reads the profile once for its display name).
    pub async fn get_personal_records(&self) -> Result<Value> {
        const METHOD: &str = "getPersonalRecords";
        let name = self
            .display_name()
            .await
            .map_err(|e| Error::wrapped(METHOD, e))?;
        self.read(
            METHOD,
            &format!(
                "/personalrecord-service/personalrecord/prs/{}",
                crate::oauth1::encode(&name)
            ),
            &[],
        )
        .await
    }

    /// `getEarnedBadges()`: the badges earned, with their category, points and dates.
    pub async fn get_earned_badges(&self) -> Result<Value> {
        self.read("getEarnedBadges", "/badge-service/badge/earned", &[])
            .await
    }

    /// `getAvailableBadges(include_exclusive)`: every badge there is, earned or not;
    /// `include_exclusive` adds the exclusive ones.
    pub async fn get_available_badges(&self, include_exclusive: bool) -> Result<Value> {
        let flag = if include_exclusive { "true" } else { "false" };
        self.read(
            "getAvailableBadges",
            "/badge-service/badge/available",
            &[("showExclusiveBadge", Some(flag))],
        )
        .await
    }

    /// One page of a challenge list; Garmin counts pages from `start = 1`.
    async fn challenge_page(
        &self,
        method: &'static str,
        path: &str,
        start: i64,
        limit: i64,
    ) -> Result<Value> {
        checked_page(method, start, limit)?;
        let (start, limit) = (start.to_string(), limit.to_string());
        self.read(
            method,
            path,
            &[
                ("start", Some(start.as_str())),
                ("limit", Some(limit.as_str())),
            ],
        )
        .await
    }

    /// `getAvailableBadgeChallenges(start, limit)`: the badge challenges you can join. Garmin
    /// counts from `start = 1`.
    pub async fn get_available_badge_challenges(&self, start: i64, limit: i64) -> Result<Value> {
        self.challenge_page(
            "getAvailableBadgeChallenges",
            "/badgechallenge-service/badgeChallenge/available",
            start,
            limit,
        )
        .await
    }

    /// `getInProgressBadgeChallenges(start, limit)`: the badge challenges you joined and have
    /// not finished.
    pub async fn get_in_progress_badge_challenges(&self, start: i64, limit: i64) -> Result<Value> {
        self.challenge_page(
            "getInProgressBadgeChallenges",
            "/badgechallenge-service/badgeChallenge/non-completed",
            start,
            limit,
        )
        .await
    }

    /// `getCompletedBadgeChallenges(start, limit)`: the badge challenges you finished.
    pub async fn get_completed_badge_challenges(&self, start: i64, limit: i64) -> Result<Value> {
        self.challenge_page(
            "getCompletedBadgeChallenges",
            "/badgechallenge-service/badgeChallenge/completed",
            start,
            limit,
        )
        .await
    }

    /// `getAvailableVirtualChallenges(start, limit)`: the virtual challenges you can join.
    pub async fn get_available_virtual_challenges(&self, start: i64, limit: i64) -> Result<Value> {
        self.challenge_page(
            "getAvailableVirtualChallenges",
            "/badgechallenge-service/virtualChallenge/available",
            start,
            limit,
        )
        .await
    }

    /// `getInProgressVirtualChallenges(start, limit)`: the virtual challenges you are in.
    pub async fn get_in_progress_virtual_challenges(
        &self,
        start: i64,
        limit: i64,
    ) -> Result<Value> {
        self.challenge_page(
            "getInProgressVirtualChallenges",
            "/badgechallenge-service/virtualChallenge/inProgress",
            start,
            limit,
        )
        .await
    }

    /// `getAdHocChallengeHistory()`: the ad hoc challenges you took part in. (Garmin answers 400
    /// to the list of available ones, so there is no read for it.)
    pub async fn get_ad_hoc_challenge_history(&self) -> Result<Value> {
        self.read(
            "getAdHocChallengeHistory",
            "/adhocchallenge-service/adHocChallenge/historical",
            &[],
        )
        .await
    }

    /// `getGoals(status, start, limit)`: your goals, one page, oldest first. Garmin counts from
    /// `start = 1`. (Garmin answers 400 without a status.)
    pub async fn get_goals(&self, status: GoalStatus, start: i64, limit: i64) -> Result<Value> {
        checked_page("getGoals", start, limit)?;
        let (start, limit) = (start.to_string(), limit.to_string());
        self.read(
            "getGoals",
            "/goal-service/goal/goals",
            &[
                ("status", Some(status.as_str())),
                ("start", Some(start.as_str())),
                ("limit", Some(limit.as_str())),
                ("sortOrder", Some("asc")),
            ],
        )
        .await
    }

    /// `getStepsGoal(date)`: the daily step goal in force on `date` (no date means today), or
    /// `null` when Garmin has no entry for that day. Garmin has no goals read for it; it is the
    /// `stepGoal` of the day's steps entry.
    pub async fn get_steps_goal(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        let day = self.date_string(date);
        let series = self
            .read(
                "getStepsGoal",
                &format!("/usersummary-service/stats/steps/daily/{day}/{day}"),
                &[],
            )
            .await?;
        Ok(series
            .as_array()
            .and_then(|list| {
                list.iter()
                    .find(|entry| entry["calendarDate"].as_str() == Some(day.as_str()))
            })
            .map_or(Value::Null, |entry| entry["stepGoal"].clone()))
    }

    /// `getCalendarYear(year)`: the year's calendar summary (`yearItems`, `yearSummaries`).
    pub async fn get_calendar_year(&self, year: i32) -> Result<Value> {
        const METHOD: &str = "getCalendarYear";
        checked_range(METHOD, "year", i64::from(year), 1, 9999)?;
        self.read(METHOD, &format!("/calendar-service/year/{year}"), &[])
            .await
    }

    /// `getCalendarMonth(year, month)`: a month's calendar items (activities, scheduled
    /// workouts, weigh-ins, naps; see each item's `itemType`). `month` is 1 to 12; Garmin
    /// counts from 0 and this converts.
    pub async fn get_calendar_month(&self, year: i32, month: u32) -> Result<Value> {
        const METHOD: &str = "getCalendarMonth";
        checked_range(METHOD, "year", i64::from(year), 1, 9999)?;
        checked_range(METHOD, "month", i64::from(month), 1, 12)?;
        self.read(
            METHOD,
            &format!("/calendar-service/year/{year}/month/{}", month - 1),
            &[],
        )
        .await
    }

    /// `getCalendarWeek(year, month, day, monday_start)`: the calendar items of the week that
    /// holds that day, the week starting on Monday or on Sunday. `month` is 1 to 12.
    pub async fn get_calendar_week(
        &self,
        year: i32,
        month: u32,
        day: u32,
        monday_start: bool,
    ) -> Result<Value> {
        const METHOD: &str = "getCalendarWeek";
        checked_range(METHOD, "year", i64::from(year), 1, 9999)?;
        checked_range(METHOD, "month", i64::from(month), 1, 12)?;
        checked_range(METHOD, "day", i64::from(day), 1, 31)?;
        if chrono::NaiveDate::from_ymd_opt(year, month, day).is_none() {
            return Err(invalid(METHOD, "year, month and day are not a date"));
        }
        self.read(
            METHOD,
            &format!(
                "/calendar-service/year/{year}/month/{}/day/{day}/start/{}",
                month - 1,
                u8::from(monday_start)
            ),
            &[],
        )
        .await
    }

    /// `getTrainingPlans(start, limit)`: your training plans (`trainingPlanList`) and the
    /// filter the list was made with. Garmin counts from `start = 1`.
    pub async fn get_training_plans(&self, start: i64, limit: i64) -> Result<Value> {
        checked_page("getTrainingPlans", start, limit)?;
        let (start, limit) = (start.to_string(), limit.to_string());
        self.read(
            "getTrainingPlans",
            "/trainingplan-service/trainingplan/plans",
            &[
                ("start", Some(start.as_str())),
                ("limit", Some(limit.as_str())),
            ],
        )
        .await
    }

    /// `getCourses()`: your courses (`courseId`, name, distance, elevation, activity type).
    pub async fn get_courses(&self) -> Result<Value> {
        self.read("getCourses", "/course-service/course", &[]).await
    }

    /// `getCourse(id)`: one course, with its description and route points.
    pub async fn get_course(&self, course_id: u64) -> Result<Value> {
        const METHOD: &str = "getCourse";
        if course_id == 0 {
            return Err(Error::in_method(METHOD, "Missing courseId".to_owned()));
        }
        self.read(METHOD, &format!("/course-service/course/{course_id}"), &[])
            .await
    }

    /// `getMenstrualDay(date)`: the day's menstrual cycle log (no date means today). An empty
    /// string when nothing is logged.
    pub async fn get_menstrual_day(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        self.read_day(
            "getMenstrualDay",
            "/periodichealth-service/menstrualcycle/dayview",
            date,
        )
        .await
    }

    /// `getMenstrualSummary(date)`: the cycle summary around a day (no date means today). An
    /// empty string when there is none.
    pub async fn get_menstrual_summary(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        self.read_day(
            "getMenstrualSummary",
            "/periodichealth-service/menstrualcycle/summary",
            date,
        )
        .await
    }

    /// `getMenstrualCalendar(start, end)`: the cycles in a span (no end means today):
    /// `cycleSummaries` and the days with notes, ovulation or symptoms logged.
    pub async fn get_menstrual_calendar(
        &self,
        start: DateTime<Utc>,
        end: Option<DateTime<Utc>>,
    ) -> Result<Value> {
        let (from, to) = (self.date_string(Some(start)), self.date_string(end));
        self.read(
            "getMenstrualCalendar",
            &format!("/periodichealth-service/menstrualcycle/calendar/{from}/{to}"),
            &[],
        )
        .await
    }

    /// `getPregnancySnapshot()`: the pregnancy summary. An empty string when there is none.
    pub async fn get_pregnancy_snapshot(&self) -> Result<Value> {
        self.read(
            "getPregnancySnapshot",
            "/periodichealth-service/menstrualcycle/pregnancysnapshot",
            &[],
        )
        .await
    }

    /// `getFoodLogs(date)`: the foods logged on a day (no date means today), with serving sizes
    /// and the day's `mealDetails`.
    pub async fn get_food_logs(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        self.read_day("getFoodLogs", "/nutrition-service/food/logs", date)
            .await
    }

    /// `getNutritionSettings(date)`: the nutrition settings in force on a day (no date means
    /// today). An empty string when there are none.
    pub async fn get_nutrition_settings(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        self.read_day("getNutritionSettings", "/nutrition-service/settings", date)
            .await
    }

    /// `getMeals(date)`: the meals of a day (no date means today).
    pub async fn get_meals(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        self.read_day("getMeals", "/nutrition-service/meals", date)
            .await
    }

    /// `getGearListV2(start, limit)`: the gear list the web app uses. Each entry has the dashed
    /// `uuid` the v2 calls take.
    pub async fn get_gear_list_v2(&self, start: i64, limit: i64) -> Result<Value> {
        const METHOD: &str = "getGearListV2";
        if start < 0 {
            return Err(invalid(METHOD, "start must be non-negative"));
        }
        if limit <= 0 {
            return Err(invalid(METHOD, "limit must be a positive integer"));
        }
        checked_page(METHOD, start, limit)?;
        let (start, limit) = (start.to_string(), limit.to_string());
        self.read(
            METHOD,
            "/gear-service/gear/v2/list",
            &[("start", Some(&start)), ("limit", Some(&limit))],
        )
        .await
    }

    /// `getGearDetailsV2(uuid)`: one piece of gear, by the dashed uuid of `get_gear_list_v2`.
    pub async fn get_gear_details_v2(&self, gear_uuid: &str) -> Result<Value> {
        const METHOD: &str = "getGearDetailsV2";
        checked_uuid(METHOD, "gearUuid", gear_uuid)?;
        self.read(METHOD, &format!("/gear-service/gear/v2/{gear_uuid}"), &[])
            .await
    }

    /// `getCourseFavorites()`: the courses marked as favourite.
    pub async fn get_course_favorites(&self) -> Result<Value> {
        self.read(
            "getCourseFavorites",
            "/course-service/course/favorites",
            &[],
        )
        .await
    }

    /// `convertActivityToCourse(activityId)`: an activity's track as a course object that is not
    /// saved yet; pass it to `create_course` to save it.
    pub async fn convert_activity_to_course(&self, activity_id: u64) -> Result<Value> {
        const METHOD: &str = "convertActivityToCourse";
        checked_id(METHOD, "activityId", activity_id)?;
        self.read(
            METHOD,
            &format!("/course-service/course/convert/activity/{activity_id}"),
            &[],
        )
        .await
    }
}
