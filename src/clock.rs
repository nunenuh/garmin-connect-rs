//! Time, randomness and time zone, behind one trait so tests can replay a capture.

use chrono::{FixedOffset, Offset, TimeZone};
use chrono_tz::Tz;
use std::sync::Arc;

/// Where the client gets nonces, timestamps, the current time and the local offset.
///
/// You may implement this (see `Builder::clock`). A method added to it in a later release has a
/// default body, so an implementation written today keeps compiling.
pub trait Clock: Send + Sync {
    /// An `OAuth1` nonce (`oauth-1.0a`'s `getNonce`).
    fn nonce(&self) -> String;
    /// Whole seconds since the Unix epoch (`getTimeStamp`).
    fn timestamp(&self) -> u64;
    /// Milliseconds since the Unix epoch (`Date.now()`).
    fn now_ms(&self) -> i64;
    /// The local UTC offset at `ms` (Luxon's `toLocal()`).
    fn offset_at(&self, ms: i64) -> FixedOffset;

    /// JavaScript's reading of a local date-time (`new Date("2025-03-09T02:30:00")`):
    /// `wall_ms` is the wall clock as if it were UTC, and the answer is the instant that
    /// wall clock shows in the local zone. Like the ECMAScript rules, an ambiguous time
    /// (clocks go back) takes the earlier instant, and a time that does not exist
    /// (clocks go forward) is read with the offset from before the change.
    fn local_to_ms(&self, wall_ms: i64) -> i64 {
        const DAY_MS: i64 = 86_400_000;
        let before = i64::from(self.offset_at(wall_ms - DAY_MS).local_minus_utc()) * 1000;
        let after = i64::from(self.offset_at(wall_ms + DAY_MS).local_minus_utc()) * 1000;
        let mut candidates = [before, after]
            .into_iter()
            .map(|off| (wall_ms - off, off))
            .filter(|(t, off)| i64::from(self.offset_at(*t).local_minus_utc()) * 1000 == *off)
            .map(|(t, _)| t)
            .collect::<Vec<_>>();
        candidates.sort_unstable();
        candidates.first().copied().unwrap_or(wall_ms - before)
    }
}

/// The real clock: system time, random nonces, the process's local time zone.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn nonce(&self) -> String {
        crate::oauth1::nonce()
    }

    fn timestamp(&self) -> u64 {
        crate::oauth1::timestamp()
    }

    fn now_ms(&self) -> i64 {
        chrono::Utc::now().timestamp_millis()
    }

    fn offset_at(&self, ms: i64) -> FixedOffset {
        chrono::Local.timestamp_millis_opt(ms).single().map_or_else(
            || FixedOffset::east_opt(0).unwrap_or_else(|| unreachable!()),
            |t| t.offset().fix(),
        )
    }
}

/// Another clock, with the local zone replaced by an IANA zone (`Builder::time_zone`): the
/// calendar day of an instant is read in that zone, whatever zone the process runs in.
pub(crate) struct ZonedClock {
    pub(crate) inner: Arc<dyn Clock>,
    pub(crate) zone: Tz,
}

impl Clock for ZonedClock {
    fn nonce(&self) -> String {
        self.inner.nonce()
    }

    fn timestamp(&self) -> u64 {
        self.inner.timestamp()
    }

    fn now_ms(&self) -> i64 {
        self.inner.now_ms()
    }

    fn offset_at(&self, ms: i64) -> FixedOffset {
        self.zone
            .timestamp_millis_opt(ms)
            .single()
            .map_or_else(|| self.inner.offset_at(ms), |t| t.offset().fix())
    }
}
