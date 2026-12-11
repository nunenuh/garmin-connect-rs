//! The writes that have **not** been confirmed against a real account, so they stay behind the
//! `unverified-writes` cargo feature and outside the 1.x semver promise (the nutrition writes are
//! in `ext_write_nutrition`). `docs/real-account.md` says why each one did not run.

use crate::client::GarminConnect;
use crate::error::Result;
use crate::ext_args::{checked_uuid, invalid};
use crate::ext_write::Verb;
use crate::ext_write_gear::sport_key;
use crate::ext_write_sleep::{offset_minutes, ordered, zone};
use chrono::{DateTime, Duration, Utc};
use chrono_tz::Tz;
use serde_json::{json, Value};

/// A whole number sends as an integer, anything else as it is.
fn number(value: f64) -> Value {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "checked to be whole and in range"
    )]
    if value.fract() == 0.0 && value.abs() < 9.0e15 {
        json!(value as i64)
    } else {
        json!(value)
    }
}

impl GarminConnect {
    /// `setGearDefault(activityType, uuid, default)`: make gear the default for an activity type
    /// (an upper-case key such as `RUNNING`), or stop it being one. This is the legacy call and
    /// takes the undashed uuid; gear made through v2 is not found by it (404), so use
    /// `activity_type_keys` of `update_gear` for that. **Answers 404 on a real account**
    /// (Garmin seems to have retired this legacy call): use `activity_type_keys` of `update_gear`
    /// instead.
    pub async fn set_gear_default(
        &self,
        activity_type: &str,
        gear_uuid: &str,
        default_gear: bool,
    ) -> Result<Value> {
        const METHOD: &str = "setGearDefault";
        let activity_type = sport_key(METHOD, "activityType", activity_type)?;
        checked_uuid(METHOD, "gearUuid", gear_uuid)?;
        let base = format!("/gear-service/gear/{gear_uuid}/activityType/{activity_type}");
        if default_gear {
            self.write(METHOD, Verb::Put, &format!("{base}/default/true"), None)
                .await
        } else {
            self.write(METHOD, Verb::Delete, &base, None).await
        }
    }

    /// `setDailyGoal(goalType, value, date)`: set a daily wellness goal for a day (no date means
    /// today): a key such as `INTENSITY_MINUTES`, `FLOORS_CLIMBED`, `HYDRATION` (millilitres) or
    /// `WEIGHT_GRAMS`, upper-cased. Use `set_steps_goal` for steps. **Not run against a real
    /// account**: no read shows a daily goal, so a change could not be checked or put back.
    pub async fn set_daily_goal(
        &self,
        goal_type: &str,
        value: f64,
        date: Option<DateTime<Utc>>,
    ) -> Result<Value> {
        const METHOD: &str = "setDailyGoal";
        let goal_type = sport_key(METHOD, "goal_type", goal_type)?;
        if !value.is_finite() || value <= 0.0 {
            return Err(invalid(METHOD, "value must be a positive number"));
        }
        let day = self.date_string(date);
        // the path uses the lower-case dashed form, except for the weight goal
        let slug = if goal_type == "WEIGHT_GRAMS" {
            goal_type.clone()
        } else {
            goal_type.to_lowercase().replace('_', "-")
        };
        let body = json!({ "goalValue": number(value), "goalType": goal_type });
        self.write(
            METHOD,
            Verb::Put,
            &format!("/goal-service/goal/user/effective/{slug}/{day}"),
            Some(&body),
        )
        .await
    }

    /// `setSleepWindow(start, end, timeZone)`: change when the night of the day you woke up
    /// (the end's day in the zone) started and ended. It reads the night, replaces its four
    /// timestamps, sends the whole record back and returns it read again; Garmin recalculates the
    /// stages. A day without a night is an error (use `create_sleep_window`). **Not run against a
    /// real account**: it rewrites a recorded night, which cannot be put back exactly.
    pub async fn set_sleep_window(
        &self,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        time_zone: &str,
    ) -> Result<Value> {
        const METHOD: &str = "setSleepWindow";
        let (day, tz) = Self::night(METHOD, start, end, time_zone)?;
        let query = [("date", Some(day.as_str()))];
        let current = self
            .read(METHOD, "/sleep-service/sleep/dailySleep", &query)
            .await?;
        let id = current
            .get("id")
            .and_then(Value::as_u64)
            .filter(|id| *id > 0);
        let (Value::Object(mut night), Some(id)) = (current, id) else {
            return Err(invalid(
                METHOD,
                &format!("no sleep record found for {day}; use create_sleep_window()"),
            ));
        };
        let local = |at: DateTime<Utc>| at.timestamp_millis() + offset_minutes(tz, at) * 60_000;
        night.insert(
            "sleepStartTimestampGMT".to_owned(),
            json!(start.timestamp_millis()),
        );
        night.insert(
            "sleepEndTimestampGMT".to_owned(),
            json!(end.timestamp_millis()),
        );
        night.insert("sleepStartTimestampLocal".to_owned(), json!(local(start)));
        night.insert("sleepEndTimestampLocal".to_owned(), json!(local(end)));
        self.write(
            METHOD,
            Verb::Put,
            &format!("/sleep-service/sleep/dailySleep/{id}"),
            Some(&Value::Object(night)),
        )
        .await?;
        self.read(METHOD, "/sleep-service/sleep/dailySleep", &query)
            .await
    }

    /// `createSleepWindow(start, end, timeZone)`: add a night to a day that has none. Garmin
    /// would silently replace an existing one (a watch's, say), so the day is read first and a
    /// night that is there is an error; so is an answer that is not a record, and nothing is sent.
    /// The read and the write are two requests: a night a watch syncs between them is still
    /// replaced. A night cannot be deleted afterwards. Returns the night read again. **Not run
    /// against a real account.**
    pub async fn create_sleep_window(
        &self,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        time_zone: &str,
    ) -> Result<Value> {
        const METHOD: &str = "createSleepWindow";
        let (day, _) = Self::night(METHOD, start, end, time_zone)?;
        let query = [("date", Some(day.as_str()))];
        let current = self
            .read(METHOD, "/sleep-service/sleep/dailySleep", &query)
            .await?;
        let Value::Object(map) = &current else {
            return Err(invalid(
                METHOD,
                &format!("Unexpected answer reading the sleep of {day}; nothing was sent"),
            ));
        };
        if map
            .get("id")
            .is_some_and(|id| !id.is_null() && *id != json!(0))
        {
            return Err(invalid(
                METHOD,
                &format!("{day} already has sleep; use set_sleep_window() to change it"),
            ));
        }
        let body = json!({
            "calendarDate": day,
            "sleepStartTimestampGMT": start.timestamp_millis(),
            "sleepEndTimestampGMT": end.timestamp_millis(),
            "sleepTimeSeconds": (end - start).num_seconds(),
            "napTimeSeconds": 0,
            "sleepWindowConfirmed": true,
            "userProfilePK": self.profile_pk(METHOD).await?,
            "sleepWindowConfirmationType": "manually_confirmed",
        });
        self.write(
            METHOD,
            Verb::Post,
            "/sleep-service/sleep/dailySleep",
            Some(&body),
        )
        .await?;
        self.read(METHOD, "/sleep-service/sleep/dailySleep", &query)
            .await
    }

    /// A night's window, checked: end after start, shorter than 24 hours. Returns the day you
    /// woke up (the end's day in the zone) and the zone.
    fn night(
        method: &'static str,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        time_zone: &str,
    ) -> Result<(String, Tz)> {
        let tz = zone(method, time_zone)?;
        ordered(method, start, end)?;
        if end - start >= Duration::hours(24) {
            return Err(invalid(
                method,
                "a sleep window must be shorter than 24 hours",
            ));
        }
        Ok((end.with_timezone(&tz).format("%Y-%m-%d").to_string(), tz))
    }
}
