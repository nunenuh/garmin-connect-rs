//! The date helpers of `dist/garmin/common/DateUtils.js` (garmin-connect 1.6.2).

use crate::clock::Clock;
use crate::error::{Error, Result};
use chrono::{DateTime, TimeZone};
use chrono_tz::Tz;

/// `toDateString(date)`: the calendar date (`YYYY-MM-DD`) of the instant in the
/// process's local time zone.
pub fn to_date_string(clock: &dyn Clock, ms: i64) -> String {
    let local_ms = ms + i64::from(clock.offset_at(ms).local_minus_utc()) * 1000;
    DateTime::from_timestamp_millis(local_ms)
        .map(|t| t.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

/// `calculateTimeDifference(start, end)`: whole hours and minutes between two times in
/// milliseconds, floored like `Math.floor` (so negative spans floor downward).
#[must_use]
pub fn calculate_time_difference(start_ms: f64, end_ms: f64) -> (f64, f64) {
    let seconds = (end_ms - start_ms) / 1000.0;
    (
        (seconds / 3600.0).floor(),
        ((seconds % 3600.0) / 60.0).floor(),
    )
}

/// `getLocalTimestamp(date, timezone)`, step for step as the original does it:
/// 1. take the UTC wall clock to milliseconds, and read it as a *local* time of the
///    process (`new Date("2025-12-10T00:00:00.000")`);
/// 2. write that instant as the wall clock of `timezone` (`toLocaleString`, which drops
///    the milliseconds);
/// 3. read that wall clock as a local time of the process again (`new Date(text)`) and
///    print it in UTC.
///
/// With a process in UTC this is the wall clock of `timezone`; in any other zone the
/// answer shifts, which is how the original behaves.
pub fn get_local_timestamp(clock: &dyn Clock, ms: i64, timezone: &str) -> Result<String> {
    let tz: Tz = timezone
        .parse()
        .map_err(|_| Error::InvalidTimeZone(timezone.to_owned()))?;
    let instant = clock.local_to_ms(ms);
    let wall = tz
        .timestamp_millis_opt(instant)
        .single()
        .ok_or_else(|| Error::InvalidTimeZone(timezone.to_owned()))?;
    let wall_ms = wall.naive_local().and_utc().timestamp_millis() / 1000 * 1000;
    let back = clock.local_to_ms(wall_ms);
    Ok(DateTime::from_timestamp_millis(back)
        .map(|t| t.format("%Y-%m-%dT%H:%M:%S%.3f").to_string())
        .unwrap_or_default())
}
