//! Weigh-in and blood-pressure writes. **Checked against a real account**, with everything
//! deleted again; the requests follow python-garminconnect (see `docs/endpoints.md`). A time is an instant and an IANA time zone:
//! the body carries the local wall clock, the GMT wall clock and, for a weigh-in, the local day.
//! Body composition is a FIT file upload in python-garminconnect and is not added here.

use crate::client::GarminConnect;
use crate::error::{Error, Result};
use crate::ext_args::{checked_id, invalid};
use crate::ext_write::Verb;
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use serde_json::{json, Value};

/// The unit of a weigh-in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WeightUnit {
    /// Kilograms (`kg`).
    Kilograms,
    /// Pounds (`lbs`).
    Pounds,
}

impl WeightUnit {
    const fn key(self) -> &'static str {
        match self {
            Self::Kilograms => "kg",
            Self::Pounds => "lbs",
        }
    }
}

const STAMP: &str = "%Y-%m-%dT%H:%M:%S%.3f";

/// An instant as (local day, local wall clock, GMT wall clock) in `time_zone`.
fn stamps(
    method: &'static str,
    instant: DateTime<Utc>,
    time_zone: &str,
) -> Result<(String, String, String)> {
    let tz: Tz = time_zone.parse().map_err(|_| {
        invalid(
            method,
            &Error::InvalidTimeZone(time_zone.to_owned()).to_string(),
        )
    })?;
    let local = instant.with_timezone(&tz);
    Ok((
        local.format("%Y-%m-%d").to_string(),
        local.format(STAMP).to_string(),
        instant.format(STAMP).to_string(),
    ))
}

fn in_range(method: &'static str, name: &str, value: u32, low: u32, high: u32) -> Result<()> {
    if (low..=high).contains(&value) {
        return Ok(());
    }
    Err(invalid(
        method,
        &format!("{name} must be an int in [{low}, {high}]"),
    ))
}

impl GarminConnect {
    pub(crate) fn instant(&self, when: Option<DateTime<Utc>>) -> DateTime<Utc> {
        when.unwrap_or_else(|| {
            DateTime::from_timestamp_millis(self.clock.now_ms()).unwrap_or_default()
        })
    }

    /// `addWeighIn(weight, unit, when, timeZone)`: add a weigh-in (no `when` means now). The
    /// weight must be positive. **Checked against a real account.**
    pub async fn add_weigh_in(
        &self,
        weight: f64,
        unit: WeightUnit,
        when: Option<DateTime<Utc>>,
        time_zone: &str,
    ) -> Result<Value> {
        const METHOD: &str = "addWeighIn";
        if !weight.is_finite() || weight <= 0.0 {
            return Err(invalid(METHOD, "weight must be a positive number"));
        }
        let (day, local, gmt) = stamps(METHOD, self.instant(when), time_zone)?;
        let body = json!({
            "date": day,
            "dateTimestamp": local,
            "gmtTimestamp": gmt,
            "unitKey": unit.key(),
            "sourceType": "MANUAL",
            "value": weight,
        });
        self.write(
            METHOD,
            Verb::Post,
            "/weight-service/user-weight",
            Some(&body),
        )
        .await
    }

    /// `addWeighInRaw(body)`: POST `/weight-service/user-weight` with `body` exactly as given
    /// (`add_weigh_in` builds Garmin's payload and adds `date` and `sourceType`). For a
    /// caller that sends its own, such as `{dateTimestamp, gmtTimestamp, unitKey, value}`. The
    /// endpoint is the one `add_weigh_in` uses (checked against a real account); a body without
    /// `date` and `sourceType` was only run against the fake server.
    pub async fn add_weigh_in_raw(&self, body: &Value) -> Result<Value> {
        self.write(
            "addWeighInRaw",
            Verb::Post,
            "/weight-service/user-weight",
            Some(body),
        )
        .await
    }

    /// `deleteWeighIn(weightPk, date)`: delete one weigh-in; `weight_pk` is the `samplePk` of
    /// the weigh-in. **Checked against a real account.**
    /// `date` is any instant on the entry's day and `time_zone` the zone the entry was added
    /// with (the account's): the day is read in that zone. With another day Garmin answers 2xx
    /// and deletes nothing (checked on a real account, with the process in UTC).
    pub async fn delete_weigh_in(
        &self,
        weight_pk: u64,
        date: DateTime<Utc>,
        time_zone: &str,
    ) -> Result<Value> {
        const METHOD: &str = "deleteWeighIn";
        checked_id(METHOD, "weightPk", weight_pk)?;
        let day = crate::ext_write_sleep::day_in(METHOD, date, time_zone)?;
        self.write(
            METHOD,
            Verb::Delete,
            &format!("/weight-service/weight/{day}/byversion/{weight_pk}"),
            None,
        )
        .await
    }

    /// `setBloodPressure(systolic, diastolic, pulse, when, timeZone, notes)`: add a reading
    /// (no `when` means now). The ranges are 70 to 260, 40 to 150 and, for a pulse, 20 to 250.
    /// **Checked against a real account.**
    pub async fn set_blood_pressure(
        &self,
        systolic: u32,
        diastolic: u32,
        pulse: Option<u32>,
        when: Option<DateTime<Utc>>,
        time_zone: &str,
        notes: &str,
    ) -> Result<Value> {
        const METHOD: &str = "setBloodPressure";
        let (_, local, gmt) = stamps(METHOD, self.instant(when), time_zone)?;
        in_range(METHOD, "systolic", systolic, 70, 260)?;
        in_range(METHOD, "diastolic", diastolic, 40, 150)?;
        let mut body = json!({
            "measurementTimestampLocal": local,
            "measurementTimestampGMT": gmt,
            "systolic": systolic,
            "diastolic": diastolic,
            "sourceType": "MANUAL",
            "notes": notes,
        });
        if let Some(pulse) = pulse {
            in_range(METHOD, "pulse", pulse, 20, 250)?;
            body["pulse"] = json!(pulse);
        }
        self.write(
            METHOD,
            Verb::Post,
            "/bloodpressure-service/bloodpressure",
            Some(&body),
        )
        .await
    }

    /// `updateBloodPressure(measurement, notes)`: change the note of a reading. `measurement` is
    /// an entry of `get_blood_pressure`'s `measurements`, identified by its `version`. Garmin
    /// stores only the note (python-garminconnect: changed values are echoed but not kept), so
    /// to fix a value delete the reading and add it again. **Checked against a real account.**
    pub async fn update_blood_pressure(&self, measurement: &Value, notes: &str) -> Result<Value> {
        const METHOD: &str = "updateBloodPressure";
        let Some(map) = measurement.as_object() else {
            return Err(invalid(
                METHOD,
                "measurement must be a blood pressure entry",
            ));
        };
        if map.get("version").is_none_or(Value::is_null) {
            return Err(invalid(
                METHOD,
                "measurement must be a blood pressure entry with a 'version'",
            ));
        }
        let mut body = map.clone();
        body.insert("notes".to_owned(), json!(notes));
        self.write(
            METHOD,
            Verb::Put,
            "/bloodpressure-service/bloodpressure",
            Some(&Value::Object(body)),
        )
        .await
    }

    /// `deleteBloodPressure(version, date)`: delete one reading by its `version`. Checked
    /// against a real account.
    /// `date` is any instant on the entry's day and `time_zone` the zone the entry was added
    /// with (the account's): the day is read in that zone. With another day Garmin answers 2xx
    /// and deletes nothing (checked on a real account, with the process in UTC).
    pub async fn delete_blood_pressure(
        &self,
        version: u64,
        date: DateTime<Utc>,
        time_zone: &str,
    ) -> Result<Value> {
        const METHOD: &str = "deleteBloodPressure";
        checked_id(METHOD, "version", version)?;
        let day = crate::ext_write_sleep::day_in(METHOD, date, time_zone)?;
        self.write(
            METHOD,
            Verb::Delete,
            &format!("/bloodpressure-service/bloodpressure/{day}/{version}"),
            None,
        )
        .await
    }
}
