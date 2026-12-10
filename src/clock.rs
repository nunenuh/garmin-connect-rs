//! Time, randomness and time zone, behind one trait so tests can replay a capture.

use chrono::{FixedOffset, Offset, TimeZone};

/// Where the client gets nonces, timestamps, the current time and the local offset.
pub trait Clock: Send + Sync {
    /// An OAuth1 nonce (`oauth-1.0a`'s `getNonce`).
    fn nonce(&self) -> String;
    /// Whole seconds since the Unix epoch (`getTimeStamp`).
    fn timestamp(&self) -> u64;
    /// Milliseconds since the Unix epoch (`Date.now()`).
    fn now_ms(&self) -> i64;
    /// The local UTC offset at `ms` (Luxon's `toLocal()`).
    fn offset_at(&self, ms: i64) -> FixedOffset;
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
