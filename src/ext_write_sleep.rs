//! Sleep writes: notes, naps and a night's window. Notes and naps were **checked against a real
//! account**, with everything reverted; the two night-window writes were not run, because a
//! night cannot be deleted. The requests follow python-garminconnect (see `docs/endpoints.md`).
//!
//! Times are instants plus an IANA time zone, which must be the profile's: Garmin files a night
//! under the day you woke up and a nap under its day in that zone. The day is worked out from
//! the end of the night or nap in that zone, so it is never a second argument that can disagree.

use crate::client::GarminConnect;
use crate::error::{Error, Result};
use crate::ext_args::invalid;
use crate::ext_write::Verb;
use chrono::{DateTime, Duration, NaiveDateTime, Offset, TimeZone, Utc};
use chrono_tz::Tz;
use serde_json::{json, Value};

const NAP_STAMP: &str = "%Y-%m-%dT%H:%M:%S";

fn zone(method: &'static str, time_zone: &str) -> Result<Tz> {
    time_zone.parse().map_err(|_| {
        invalid(
            method,
            &Error::InvalidTimeZone(time_zone.to_owned()).to_string(),
        )
    })
}

fn whole_seconds(method: &'static str, name: &str, at: DateTime<Utc>) -> Result<()> {
    if at.timestamp_subsec_nanos() != 0 {
        return Err(invalid(
            method,
            &format!("{name} must be a whole second (no fraction)"),
        ));
    }
    Ok(())
}

fn ordered(method: &'static str, start: DateTime<Utc>, end: DateTime<Utc>) -> Result<()> {
    if end <= start {
        return Err(invalid(method, "the end must be after the start"));
    }
    Ok(())
}

/// A nap time as Garmin returns it (`2026-12-04T13:00:00.0`, GMT) in epoch milliseconds.
fn nap_ms(text: &str) -> Option<i64> {
    let whole = text.trim().split('.').next()?;
    NaiveDateTime::parse_from_str(whole, NAP_STAMP)
        .ok()
        .map(|t| t.and_utc().timestamp_millis())
}

/// Minutes from GMT to the zone's local time at an instant.
fn offset_minutes(tz: Tz, at: DateTime<Utc>) -> i64 {
    i64::from(
        tz.offset_from_utc_datetime(&at.naive_utc())
            .fix()
            .local_minus_utc(),
    ) / 60
}

impl GarminConnect {
    /// The profile id as the number Garmin uses (a string when it is not one).
    async fn profile_pk(&self, method: &'static str) -> Result<Value> {
        let id = self
            .profile_id()
            .await
            .map_err(|e| Error::wrapped(method, e))?;
        Ok(id.parse::<u64>().map_or_else(|_| json!(id), |n| json!(n)))
    }

    /// The body of a nap, checked: end after start, whole seconds, 5 minutes to 3 hours.
    async fn nap_body(
        &self,
        method: &'static str,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        time_zone: &str,
    ) -> Result<serde_json::Map<String, Value>> {
        let tz = zone(method, time_zone)?;
        ordered(method, start, end)?;
        whole_seconds(method, "the start", start)?;
        whole_seconds(method, "the end", end)?;
        let length = end - start;
        if length < Duration::minutes(5) || length > Duration::hours(3) {
            return Err(invalid(method, "a nap must last from 5 minutes to 3 hours"));
        }
        let Value::Object(body) = json!({
            "calendarDate": end.with_timezone(&tz).format("%Y-%m-%d").to_string(),
            "userProfilePK": self.profile_pk(method).await?,
            "napTimeSec": length.num_seconds(),
            "napStartTimestampGMT": format!("{}.0", start.format(NAP_STAMP)),
            "napEndTimestampGMT": format!("{}.0", end.format(NAP_STAMP)),
            "napStartTimeOffset": offset_minutes(tz, start),
            "napEndTimeOffset": offset_minutes(tz, end),
            "napSource": 2,
        }) else {
            unreachable!("a JSON object literal")
        };
        Ok(body)
    }

    /// `setSleepNote(date, note)`: the note on a day's sleep (`""` sets an empty one). **Not run
    /// against a real account.**
    pub async fn set_sleep_note(&self, date: DateTime<Utc>, note: &str) -> Result<Value> {
        let day = self.date_string(Some(date));
        self.write(
            "setSleepNote",
            Verb::Put,
            &format!("/sleep-service/sleep/dailySleep/{day}/note"),
            Some(&json!({ "userNote": note })),
        )
        .await
    }

    /// `deleteSleepNote(date)`: remove the note (the night itself cannot be deleted). **Not run
    /// against a real account.**
    pub async fn delete_sleep_note(&self, date: DateTime<Utc>) -> Result<Value> {
        let day = self.date_string(Some(date));
        self.write(
            "deleteSleepNote",
            Verb::Delete,
            &format!("/sleep-service/sleep/dailySleep/{day}/note"),
            None,
        )
        .await
    }

    /// `addNap(start, end, timeZone)`: add a nap of 5 minutes to 3 hours, in whole seconds. Garmin
    /// only takes a nap that ends today in the profile's zone and refuses one that overlaps
    /// another. **Checked against a real account.**
    pub async fn add_nap(
        &self,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        time_zone: &str,
    ) -> Result<Value> {
        const METHOD: &str = "addNap";
        let body = self.nap_body(METHOD, start, end, time_zone).await?;
        self.write(
            METHOD,
            Verb::Post,
            "/sleep-service/sleep/nap",
            Some(&Value::Object(body)),
        )
        .await
    }

    /// `deleteNap(date, napStart)`: delete the nap that starts at `nap_start` (whole seconds) on
    /// a day. **Checked against a real account.**
    pub async fn delete_nap(&self, date: DateTime<Utc>, nap_start: DateTime<Utc>) -> Result<Value> {
        const METHOD: &str = "deleteNap";
        whole_seconds(METHOD, "nap_start", nap_start)?;
        let day = self.date_string(Some(date));
        self.write(
            METHOD,
            Verb::Delete,
            &format!(
                "/sleep-service/sleep/nap/{day}/{}",
                nap_start.timestamp_millis()
            ),
            None,
        )
        .await
    }

    /// `setNapWindow(date, currentStart, start, end, timeZone)`: move a nap. The nap that starts
    /// at `current_start` on `date` is read with `get_naps` for its end and device, and the new
    /// times follow the rules of `add_nap`. **Checked against a real account.**
    pub async fn set_nap_window(
        &self,
        date: DateTime<Utc>,
        current_start: DateTime<Utc>,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        time_zone: &str,
    ) -> Result<Value> {
        const METHOD: &str = "setNapWindow";
        whole_seconds(METHOD, "current_start", current_start)?;
        let mut body = self.nap_body(METHOD, start, end, time_zone).await?;
        let day = self.date_string(Some(date));
        let naps = self
            .read(
                METHOD,
                &format!("/sleep-service/sleep/naps/{day}"),
                &[("includeOverlaps", Some("true"))],
            )
            .await?;
        let wanted = current_start.timestamp_millis();
        let current = naps
            .as_array()
            .into_iter()
            .flatten()
            .find(|nap| {
                nap.get("napStartTimestampGMT")
                    .and_then(Value::as_str)
                    .and_then(nap_ms)
                    == Some(wanted)
            })
            .ok_or_else(|| {
                invalid(
                    METHOD,
                    &format!("no nap on {day} starts at {}", current_start.to_rfc3339()),
                )
            })?;
        let old_end = current
            .get("napEndTimestampGMT")
            .and_then(Value::as_str)
            .and_then(nap_ms)
            .ok_or_else(|| {
                invalid(
                    METHOD,
                    &format!("the nap on {day} has no end time in Garmin's answer"),
                )
            })?;
        if let Some(device) = current.get("deviceId").filter(|d| !d.is_null()) {
            body.insert("deviceId".to_owned(), device.clone());
        }
        self.write(
            METHOD,
            Verb::Put,
            &format!("/sleep-service/sleep/nap/{day}/{wanted}/{old_end}"),
            Some(&Value::Object(body)),
        )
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
}
