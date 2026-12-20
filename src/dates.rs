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

/// `getLocalTimestamp(date, timezone)`: the wall clock of `timezone` at the instant `ms`, to
/// the second, as `YYYY-MM-DDTHH:MM:SS.000`.
///
/// The original library computes this by reading the UTC wall clock as a *local* time of the
/// process and back, so in any process zone but UTC its answer is shifted (the instant
/// 2026-12-11T20:00Z in `Asia/Tokyo` came out as 11:00 instead of 05:00 the next day when the
/// process ran in Tokyo). This function does not read the process zone: the answer is the
/// same everywhere, and equal to the original's in a UTC process. `clock` is kept for the
/// signature; it is not used.
pub fn get_local_timestamp(_clock: &dyn Clock, ms: i64, timezone: &str) -> Result<String> {
    let tz: Tz = timezone
        .parse()
        .map_err(|_| Error::InvalidTimeZone(timezone.to_owned()))?;
    let wall = tz
        .timestamp_millis_opt(ms)
        .single()
        .ok_or_else(|| Error::InvalidTimeZone(timezone.to_owned()))?;
    let wall_ms = wall.naive_local().and_utc().timestamp_millis() / 1000 * 1000;
    Ok(DateTime::from_timestamp_millis(wall_ms)
        .map(|t| t.format("%Y-%m-%dT%H:%M:%S%.3f").to_string())
        .unwrap_or_default())
}
