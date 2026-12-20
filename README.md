# garmin-connect-rs

[![crates.io](https://img.shields.io/crates/v/garmin-connect.svg)](https://crates.io/crates/garmin-connect)
[![docs.rs](https://img.shields.io/docsrs/garmin-connect)](https://docs.rs/garmin-connect)
[![CI](https://github.com/nunenuh/garmin-connect-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/nunenuh/garmin-connect-rs/actions/workflows/ci.yml)
[![MSRV](https://img.shields.io/badge/MSRV-1.88-blue)](docs/stability.md)
[![License: MIT](https://img.shields.io/crates/l/garmin-connect.svg)](LICENSE)
[![coverage](https://img.shields.io/badge/coverage-%E2%89%A595%25%20enforced%20by%20CI-brightgreen)](https://github.com/nunenuh/garmin-connect-rs/actions/workflows/ci.yml)
[![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/nunenuh/garmin-connect-rs/badge)](https://scorecard.dev/viewer/?uri=github.com/nunenuh/garmin-connect-rs)
[![dependency status](https://deps.rs/crate/garmin-connect/latest/status.svg)](https://deps.rs/crate/garmin-connect/latest)

A Rust client for [Garmin Connect](https://connect.garmin.com): log in, reuse the tokens, and read
or write your own data (activities, sleep, heart rate, training metrics, weight, gear, the
calendar, nutrition and more). Async, built on `reqwest` and `tokio`.

> **Unofficial.** Not affiliated with, endorsed by, or supported by Garmin Ltd.
> "Garmin" and "Garmin Connect" are trademarks of Garmin Ltd. This crate talks to
> undocumented endpoints that Garmin can change at any time. Use it on your own account.

It began as a port of the JavaScript library
[`garmin-connect`](https://github.com/Pythe1337N/garmin-connect) 1.6.2 (MIT): all 33 members of its
`GarminConnect` class are here, and the token files are the same ones, so a session started by one
keeps working in the other. On top of that it adds **99 reads** and **62 writes** the original does
not have, most with typed responses.

## Install

```toml
[dependencies]
garmin-connect = "1"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

The minimum supported Rust version is 1.88 (raised only in a minor release).

## A first program

```rust,no_run
use garmin_connect::{Credentials, GarminConnect};

#[tokio::main]
async fn main() -> garmin_connect::Result<()> {
    let gc = GarminConnect::new(Credentials::new("me@example.com", "secret"), "garmin.com")?;

    // Reuse saved tokens (also the files the JavaScript library writes), else log in.
    if gc.load_token_by_file("tokens".as_ref()).await.is_err() {
        gc.login().await?;
    }
    let profile = gc.get_user_profile().await?;
    println!("{}", profile["displayName"]);

    // Save again: a request may have refreshed the OAuth2 token.
    gc.export_token_to_file("tokens".as_ref()).await?;
    Ok(())
}
```

Never log in on every run: Garmin locks accounts that do. The [guide](docs/guide.md) covers token
reuse, the two-step login for an account with multi-factor authentication, typed responses, errors,
rate limits and how to test your own code.

## What it covers

| Area | What is there |
|---|---|
| Login | SSO with username and password; OAuth1 to OAuth2 exchange and refresh; token export and import; two-step MFA login (**experimental**, see below) |
| The original's 33 methods | profile and settings, activities (list, get, count, delete, download as ZIP, TCX, GPX or KML, upload FIT, GPX or TCX), workouts, steps, sleep, heart rate, weight, hydration, golf, and `get` / `post` / `put` / `delete` |
| 99 extension reads | HRV, stress, Body Battery, respiration, SpO2, Training Readiness and Status, VO2 max, race predictions, activity search and detail, daily and weekly statistics, sleep, weight and blood pressure, lifetime totals, gear, devices, personal records, badges, goals, the calendar, plans, courses, menstrual data, nutrition. [Full list](docs/reads.md) |
| 75 typed forms | `*_typed` methods return structs generated from the original's TypeScript declarations or from real answers; every field is optional and unknown keys are kept |
| 62 extension writes | the calendar, activities, gear, weigh-ins and blood pressure, sleep, goals and zones, courses, nutrition, devices. 48 always available (47 run on a real account); 14 behind the `unverified-writes` feature. [Full list](docs/writes.md) |
| Rate limits | 429 and 427 are retried with a backoff; a login is never retried |

## How this is checked

Only checks that exist and run are listed here. The real-account checks were last run on 2026-12-11; the reads and the write added in 1.1.0 were run there on 2026-12-21.

| Check | What it does | Where |
|---|---|---|
| Tests on three systems | Over 400 tests on Ubuntu, macOS and Windows, with and without the `unverified-writes` feature. Each method is tested for its verb, path, query, body bytes, error and empty answer against a fake server; the original's requests are compared with golden captures of the real JavaScript library | [CI](https://github.com/nunenuh/garmin-connect-rs/actions/workflows/ci.yml) |
| A real account | Every read was run against a real account. **47 of the 62 extension writes** were run there too: written, read back, reverted, read back again (`examples/writes_check.rs`). That run found a delete that silently did nothing on the wrong day, now fixed | [docs/real-account.md](docs/real-account.md) |
| Coverage | `cargo llvm-cov` over the whole suite: 98% of lines, 96% of functions, 95% of regions (measured on 2026-12-11, `--all-features`). CI fails below 95% of lines | CI job `coverage` |
| Static analysis | GitHub CodeQL for Rust on every push and pull request, and weekly | [Code scanning](https://github.com/nunenuh/garmin-connect-rs/security/code-scanning) |
| Lints | `cargo fmt`, `clippy` with `pedantic` and warnings as errors, `rustdoc` warnings as errors, `unsafe_code = "forbid"`, `missing_docs` | [CI](https://github.com/nunenuh/garmin-connect-rs/actions/workflows/ci.yml), `[lints]` in `Cargo.toml` |
| Dependencies | `cargo deny`: advisories, licences, bans and sources; `cargo machete` for unused ones; Dependabot for cargo and Actions. Two advisories are accepted by ID, with the reason written next to them (chrono is unmaintained, see [stability](docs/stability.md)) | [`deny.toml`](deny.toml) |
| API compatibility | `cargo semver-checks` against the latest crates.io release on every change | CI job `semver` |
| MSRV | Builds on Rust 1.88 with the committed `Cargo.lock` and with a freshly resolved one, which is what a user gets | CI |
| Packaging | `cargo package --locked` on every change; a weekly run catches a dependency that breaks without a commit | CI |
| OpenSSF Scorecard | An outside scorer of supply-chain practice, run weekly and on every push to `main`. 6.0 of 10 on 2026-12-11. Full marks for pinned dependencies, token permissions, dangerous workflows, security policy, CI tests and a dependency-update tool; partial for branch protection (the CI checks are required, no human review is, because there is one maintainer) and static analysis (CodeQL started today); zero for code review and "maintained" (the repository is under 90 days old). The "vulnerabilities" check also counts the two chrono advisories and the npm packages of the golden-capture tool, which is development-only and pinned on purpose (see `tools/golden/README.md`) | [scorecard.dev](https://scorecard.dev/viewer/?uri=github.com/nunenuh/garmin-connect-rs) |
| Supply chain | GitHub Actions pinned by commit SHA, read-only workflow permissions, private vulnerability reporting | [SECURITY.md](SECURITY.md) |

What is **not** checked, said plainly:

- **The 14 writes behind `unverified-writes`** ([#201](https://github.com/nunenuh/garmin-connect-rs/issues/201)) have only run against a fake server: the ten
  nutrition writes (Garmin answers 403 to the test account), `set_gear_default`, `set_daily_goal`
  and the two sleep-window writes. Try one on an account you can spare before you rely on it.
- **The MFA login** ([#202](https://github.com/nunenuh/garmin-connect-rs/issues/202)) has only run against a fake server (its requests follow garth 0.4.46's sign-in);
  no account with MFA has tried it.
- **`garmin.cn`** ([#203](https://github.com/nunenuh/garmin-connect-rs/issues/203)) is checked by how each URL is built (the `garmin.com` one with the host swapped),
  not by an answer from China's servers.
- **Garmin can change an endpoint at any time**, and can refuse a client by its TLS fingerprint. This
  crate uses `reqwest` with rustls, which looks like no browser, and does nothing to hide that.

## From JavaScript to Rust

| JavaScript | Rust |
|---|---|
| `new GarminConnect({username, password}, domain)` | `GarminConnect::new(Credentials::new(u, p), domain)` |
| `login()` / `login(u, p)` | `login()` / `login_with(u, p)` |
| `exportTokenToFile(dir)` / `loadTokenByFile(dir)` | `export_token_to_file(dir)` / `load_token_by_file(dir)` |
| `exportToken()` / `loadToken(o1, o2)` | `export_token()` / `load_token(o1, o2)` |
| `getUserProfile()` / `getUserSettings()` | `get_user_profile()` / `get_user_settings()` |
| `getActivities(start, limit, type, subType)` | `get_activities(start, limit, type, sub_type)` |
| `getActivity({activityId})` / `countActivities()` | `get_activity(id)` / `count_activities()` |
| `deleteActivity({activityId})` | `delete_activity(id)` |
| `downloadOriginalActivityData(a, dir, type)` | `download_original_activity_data(id, dir, ExportFileType)` |
| `getWorkouts(start, limit)` / `getWorkoutDetail({workoutId})` / `deleteWorkout({workoutId})` | `get_workouts(start, limit)` / `get_workout_detail(id)` / `delete_workout(id)` (ids are strings) |
| `addWorkout(w)` / `addRunningWorkout(name, meters, description)` | `add_workout(&Workout)` / `add_running_workout(name, meters, description)` (`Workout::Running` or `Workout::Detail`) |
| `getGolfSummary()` / `getGolfScorecard(id)` | `get_golf_summary()` / `get_golf_scorecard(i64)` |
| `getDailyHydration(date)` / `updateHydrationLogOunces(date, oz)` | `get_daily_hydration(Option<DateTime<Utc>>) -> f64` (ounces) / `update_hydration_log_ounces(Option<DateTime<Utc>>, f64)` |
| `getDailyWeightData(date)` / `getDailyWeightInPounds(date)` / `updateWeight(date, lbs, timezone)` | `get_daily_weight_data(Option<DateTime<Utc>>)` / `get_daily_weight_in_pounds(..) -> f64` / `update_weight(Option<DateTime<Utc>>, f64, &str)` (the zone is required here; the original falls back to the process zone) |
| `getSleepData(date)` / `getSleepDuration(date)` | `get_sleep_data(Option<DateTime<Utc>>)` / `get_sleep_duration(Option<DateTime<Utc>>)` (duration is `{hours, minutes}`; errors wrapped as in the original, a failed duration read twice) |
| `getSteps(date)` / `getHeartRate(date)` | `get_steps(Option<DateTime<Utc>>)` / `get_heart_rate(Option<DateTime<Utc>>)` (no date means now; the date is the local calendar day) |
| `uploadActivity(file, format)` | `upload_activity(path, Option<&str>)` |
| `get(url, {params})` / `get(url, {responseType: 'arraybuffer'})` | `get_with_query(url, &[(k, Option<v>)])` / `get_bytes(url)` |
| `get` / `post` / `put` / `delete` | same names; bodies are `serde_json::Value` |

See [Coming from the JavaScript library](docs/from-javascript.md) for what differs on purpose
(token refresh, timeouts, MFA, rate limits).

## Stability

From 1.0 the ported methods, the extension reads and the main types follow semver; the
`unverified-writes` feature, the hidden internal modules and the fields of the typed response
structs do not (a field's type may be corrected in a minor release). The full policy is in
[docs/stability.md](docs/stability.md).

## Documentation

| | |
|---|---|
| [Guide](docs/guide.md) | login, tokens, dates and time zones, typed responses, errors, rate limits, testing, writes |
| [Reads](docs/reads.md) · [Writes](docs/writes.md) | every method |
| [Examples](examples) | `login`, `activities`, `workouts`, `daily`, `typed` (read-only checks that print only counts and pass/fail) |
| [FAQ](docs/faq.md) | MFA, tokens, rate limits, `garmin.cn`, why `serde_json::Value` |
| [Architecture](docs/architecture.md) | where code lives and how a request travels |
| [All docs](docs/README.md) | index |

## Community

Questions and ideas are welcome: see [SUPPORT.md](SUPPORT.md). To contribute, read
[CONTRIBUTING.md](CONTRIBUTING.md) first (tests come before code; no test calls the real Garmin).
Security reports go through [SECURITY.md](SECURITY.md). Everyone taking part follows the
[Code of Conduct](CODE_OF_CONDUCT.md). Changes are in the [CHANGELOG](CHANGELOG.md).

## License

MIT, see [LICENSE](LICENSE). Includes the original library's copyright notice; see also [NOTICE](NOTICE).
