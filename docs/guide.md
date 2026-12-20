
# Guide

> **Unofficial.** Not affiliated with Garmin Ltd. It talks to undocumented endpoints that can
> change at any time; use it on your own account.

An unofficial client for Garmin Connect. Every method returns a `serde_json::Value` (so nothing
Garmin sends is lost); the ones with a declared shape also come as `*_typed`. Garmin can change
these undocumented endpoints at any time.

```toml
[dependencies]
garmin-connect = "1"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
chrono = { version = "0.4", default-features = false, features = ["clock", "std"] }
```

## Log in, and reuse the tokens

Logging in is slow and Garmin locks an account that logs in too often, so save the tokens and
load them next time. The files are the ones the JavaScript library writes
(`oauth1_token.json`, `oauth2_token.json`), so an existing session keeps working.

```rust,no_run
use garmin_connect::{Credentials, GarminConnect};

# async fn run() -> garmin_connect::Result<()> {
let gc = GarminConnect::new(Credentials::new("me@example.com", "secret"), "garmin.com")?;

// Reuse saved tokens, else log in.
if gc.load_token_by_file("tokens".as_ref()).await.is_err() {
    gc.login().await?;
}
let profile = gc.get_user_profile().await?;
println!("{}", profile["displayName"]);

// Save again: a request may have refreshed the OAuth2 token.
gc.export_token_to_file("tokens".as_ref()).await?;
# Ok(())
# }
```

Use `"garmin.cn"` as the domain for the Chinese service. `GarminConnect::builder(credentials)`
sets the request timeout (default 45 s), the refresh deadline (default 90 s), the rate-limit
retries, other hosts and a fixed clock for tests.

## A client from a session you already hold

If another part of your system keeps the `OAuth2` access token, the display name and the profile id, build the client from them (1.3.0). No login, no profile read: requests carry exactly `Authorization: Bearer <token>`, and the methods keyed by the name or the id use the two you gave.

```rust,no_run
# use garmin_connect::GarminConnect;
# fn f(access_token: String) -> garmin_connect::Result<()> {
let gc = GarminConnect::session_builder(&access_token, "display-name", "4141")
    .time_zone("UTC")
    .rate_limit_retries(0)
    .build()?;
// or, with the default options: GarminConnect::from_access_token(&access_token, "display-name", "4141")?
# Ok(()) }
```

There is no `OAuth1` token, so nothing refreshes: when Garmin answers 401 the call fails with `Error::Http` ("ERROR: (401) ...") and nothing else is sent. Give the client tokens (`load_token`) if you want refresh back; that also forgets the name and the id.

## An account with multi-factor login (experimental)

`login()` on an MFA account is `Error::MfaRequired`. Use the two steps instead: Garmin sends the
code by email or SMS on its own. This path has only run against a fake server, because no MFA
account has tried it, so treat it as experimental.

```rust,no_run
use garmin_connect::{Credentials, GarminConnect, LoginOutcome};

# async fn run() -> garmin_connect::Result<()> {
let gc = GarminConnect::new(Credentials::new("me@example.com", "secret"), "garmin.com")?;
match gc.start_login().await? {
    LoginOutcome::MfaRequired(mut challenge) => {
        let code = String::from("123456"); // read it from the user
        // A wrong code is `Error::MfaCodeRejected` and the challenge can be used again.
        gc.resume_login(&mut challenge, &code).await?;
    }
    _ => {} // signed in
}
# Ok(())
# }
```

An `MfaChallenge` is `serde`-savable (it holds cookie values and a token, never the password), so
the code can be entered in another process.

## Reads

The 33 methods of the original (`get_activities`, `get_steps`, `get_sleep_data`, ...) are followed
by 99 extension reads: health and training metrics, activities in detail, daily and weekly
statistics, body measurements, gear, devices, records, badges, goals, the calendar, plans,
courses, menstrual data and nutrition. The README lists each with what it returns.

A day argument is an `Option<DateTime<Utc>>`; `None` is now. The day it names is the **local
calendar day** of that instant in the client's clock zone (the process's zone, unless
`Builder::clock` sets another), as in the original. `Builder::time_zone("UTC")` (any IANA name)
makes the day independent of the process, which a server should prefer to relying on `TZ`.
A caller that holds its days as `YYYY-MM-DD` text turns one into the instant a method wants with
`gc.day_instant("2025-12-09")?` (noon of that day in the client's zone), so the method reads
exactly that day. The same rule holds for every read and for the
writes that take a day (calendar, nutrition, goals, sleep notes). A write that sends a time of day
(a weigh-in, a blood pressure reading, a nap or a night's sleep) also takes an explicit IANA
`time_zone`, because its body holds the local wall clock, the GMT one and the local day;
`update_weight` requires the zone for the same reason. The deletes of a weigh-in, a blood pressure
reading and a nap take the zone too: Garmin answers 2xx to a delete on the wrong day and removes
nothing.

```rust,no_run
use chrono::{DateTime, Utc};
use garmin_connect::GarminConnect;

# async fn run(gc: GarminConnect) -> garmin_connect::Result<()> {
let day: DateTime<Utc> = "2025-12-09T12:00:00Z".parse().unwrap();
let steps = gc.get_steps(Some(day)).await?;
let hrv = gc.get_hrv_data(None).await?; // today
println!("{} {}", steps.is_array(), hrv.is_object());
# Ok(())
# }
```

Before a day has data Garmin answers with an empty body; an extension then returns the empty
string (`Value::String("")`) rather than an error.

## Typed responses

`get_heart_rate_typed`, `get_sleep_data_typed`, `get_hrv_data_typed` and about 75 more return a
struct from [`types`]. Every field is optional, unknown keys are kept in `extra`, and a `null`
reads as an absent field. The structs are `#[non_exhaustive]`, so a later release may add a
field. A response that does not fit is an [`Error::Typed`] that names the type and the path of
the mismatch. That includes the empty answer Garmin gives for a day without data (see "Reads"):
the `Value` form returns the empty string, the typed form fails with `Error::Typed`, because an
empty string is not a struct. Use the `Value` form, or treat that error as "no data", when a day
may be empty.

```rust,no_run
use garmin_connect::GarminConnect;

# async fn run(gc: GarminConnect) -> garmin_connect::Result<()> {
let hrv = gc.get_hrv_data_typed(None).await?;
println!("{hrv:?}");
# Ok(())
# }
```

## Errors

A method that wraps its failures reads `Error in <method>: <message>`, as the original does. The
error behind it is kept: [`Error::cause`] (or `std::error::Error::source`) gives it back, so you
can tell a rate limit from a bad argument.

```rust,no_run
use garmin_connect::{Error, GarminConnect};

# async fn run(gc: GarminConnect) {
if let Err(err) = gc.get_hrv_data(None).await {
    // `cause()` is `None` for an error that is not a wrapper (a bad argument has no cause).
    match err.cause().unwrap_or(&err) {
        Error::RateLimited { retry_after_secs, .. } => {
            eprintln!("slow down, Garmin says wait {retry_after_secs:?} s");
        }
        other => eprintln!("{other}"),
    }
}
# }
```

An id of `0` is the missing id and is refused before any request is sent.

## Rate limits and blocking

A request that Garmin answers with 429 (or 427) is retried three times by default, waiting 1 s,
2 s, 4 s, ... up to 30 s, or what `Retry-After` says (not more than a minute); then it fails with
`Error::RateLimited`. Change it with `Builder::rate_limit_retries` (`0` turns it off) and
`Builder::rate_limit_backoff`. The sign-in, the MFA code check and the token refresh are never
retried: repeating a login is what gets an account locked.

Garmin sits behind Cloudflare and can refuse a client by its TLS fingerprint. This crate uses
`reqwest` with rustls, which looks like no browser, and does nothing to hide that; if Garmin
blocks it, the answer is an HTTP error, not something a retry fixes.

## Testing your code

`Builder::base_urls` points the client at a fake server and `Builder::clock` fixes the time, the
nonce and the zone, so a test never calls the real Garmin. The crate's own tests do exactly this
with `wiremock`.

## Writes

The four writes of the original (`update_weight`, `update_hydration_log_ounces`,
`upload_activity`, `delete_activity`) and 47 of the extension writes (the calendar, activities,
gear, weigh-ins and blood pressure, sleep notes and naps, the step goal and the zones, courses
and devices) are always available. Each of the 47 ran against a real account, written, read back,
reverted and read back again. A time of day needs an IANA zone because the body holds the local
wall clock, the GMT one and the local day.

```rust,no_run
use garmin_connect::{GarminConnect, WeightUnit};

# async fn run(gc: GarminConnect) -> garmin_connect::Result<()> {
gc.set_activity_name(123_456, "Morning run").await?;
gc.add_weigh_in(70.5, WeightUnit::Kilograms, None, "Europe/Berlin").await?;
# Ok(())
# }
```

The other 14 are behind the cargo feature `unverified-writes`, off by default, and outside the
1.x semver promise: the ten nutrition writes (Garmin answers 403 to the test account),
`set_gear_default` (404), `set_daily_goal` (no read shows it) and the two sleep-window writes (a
night cannot be deleted). Enable them with `features = ["unverified-writes"]` and read the
README's "Writes" section first.
