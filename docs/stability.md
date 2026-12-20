# Stability: semver and MSRV for 1.x

This is the promise for the 1.x releases of `garmin-connect`. It is about the Rust API of the
crate. It cannot be about what Garmin does: the endpoints are undocumented and Garmin can change
or remove them at any time.

## What the semver promise covers

From 1.0.0, a minor or patch release does not break code that compiles against the API below, and
a breaking change waits for 2.0.0:

- the 33 members of the JavaScript library's `GarminConnect` class (and their `*_typed` forms), with
  their names, arguments and results;
- the extension **reads** (`get_*`, `search_activities`, `convert_activity_to_course`, ...) and
  their `*_typed` forms: names, arguments and the type they return;
- `Credentials`, `Builder`, `GarminConnect`'s login, token and request methods, `LoginOutcome`,
  `MfaChallenge`, `Error` and `Result`, `ExportFileType`, `ActivityFilters`, `Workout`, `Running`,
  `FilePart`, and the modules `clock`, `token` and `types`;
- the text of an error that the original also raises, and the `Error in <method>: <message>`
  wrapping.

`Error`, the enums that may grow (`LoginOutcome`, `ExportFileType`, `GoalStatus`, `DailyStat`,
`WeeklyStat`, `StatsAggregation`, `Workout`) and the structs that may grow (`Credentials`,
`ActivityFilters`, `FilePart`, every generated response struct) are `#[non_exhaustive]`, so a new
variant or field is a minor change. So are `NewGear`, `GearEdit`, `GearStatus`, `WeightUnit` and
`Tokens`. Build `ActivityFilters`, `FilePart`, `NewGear`, `GearEdit` and `Tokens` with their `new`
functions and methods, not with a struct literal (a struct literal of a `#[non_exhaustive]` type
does not compile outside this crate).

## Types from other crates

Dates are `chrono::DateTime<Utc>` and JSON is `serde_json::Value`, so those two crates are part
of the API. This crate re-exports them (`garmin_connect::chrono`, `garmin_connect::serde_json`),
so you can name the exact version it uses. Moving to a new **major** version of either is a
breaking change here and waits for 2.0.0; a minor or patch update of them is not.

**`chrono` is being wound down.** Its maintainer soft-deprecated `chrono` and `chrono-tz` in
January 2026, and RustSec lists both as unmaintained (RUSTSEC-2026-0543 and RUSTSEC-2026-0555,
September 2026). They still work, `chrono` 0.4.45 came out in June 2026, and the API of this crate
does not depend on anything that is broken. 1.x stays on `chrono` 0.4; moving the public API to
another date library (`jiff` 1.x is the likely one) is a breaking change and waits for 2.0.0.
`chrono-tz` is only used inside the crate and may be replaced in a 1.x minor release. `cargo deny`
ignores these two advisories by ID, with this reason; any other advisory fails CI. The CI workflow also runs every Monday, so a new advisory turns a build red without a push.

**What replacing them would cost** (read from the source on 2026-12-11). `chrono-tz` is named in four files (`src/dates.rs`, `src/ext_write_sleep.rs`, `src/ext_write_body.rs`, `src/ext_write_unverified.rs`) and only parses a time zone name; it can go in a 1.x minor release with `jiff` or the `iana-time-zone` data and no public change. `chrono` itself appears in 26 lines across the crate and in every date argument and result of the public API (`DateTime<Utc>`), so replacing it changes the signature of most date methods: that is a 2.0.0 job, and the 1.x line keeps `chrono` 0.4 until then. Both advisories are reviewed again on 2027-06-01 (the date in `deny.toml`).

## Traits

- `Clock` is for you to implement (`Builder::clock`). A method added to it later has a default
  body, so an existing implementation keeps compiling.
- `types::UnknownFields` is sealed: it is implemented for the types of this crate and for no
  other, so a method can be added to it in a minor release.

## What it does not cover

- **The `unverified-writes` feature.** It holds the 14 writes that did not run against a real
  account (`docs/real-account.md` says which and why): the ten nutrition writes,
  `set_gear_default`, `set_daily_goal`, `set_sleep_window` and `create_sleep_window`. Any of them
  may change its arguments or its body in any release, and the feature may gain or lose methods,
  until it has been confirmed. A write leaves the feature (and becomes part of the promise) in a
  minor release, after a real-account run, with a CHANGELOG note. The other 47 writes ran on
  2026-12-11 and 2026-12-21, are always available and are inside the promise like any method; Garmin can still
  change what it answers, which the promise does not cover (see below).
- **The fields of the typed response structs.** They are inferred from the answers of one account
  (a read-only probe, key names and kinds). If a field turns out to have another type, it is
  corrected in a minor release and the CHANGELOG says so (v0.9.0 did this once, for
  `ActivityGear.date_end`). New fields are minor changes (the structs are `#[non_exhaustive]`).
  Use the `serde_json::Value` method when you need to be safe from that.
- **What Garmin sends.** A `Value` holds whatever Garmin answers; a key that disappears is not a
  breaking change. A path that Garmin removes makes a method fail with an HTTP error; that is fixed
  in a patch or minor release, not a major one.
- **The hidden modules** `auth`, `dates`, `http`, `oauth1` and `sso` (public only so the tests and
  examples can use them), the examples, and `tools/`.
- **The experimental MFA login.** It has only run against a fake server. Its types
  (`start_login`, `resume_login`, `MfaChallenge`) follow the semver rule above, but its behaviour
  is a best effort until an MFA account has tried it.

## MSRV

The minimum supported Rust version is **1.88** (`rust-version` in `Cargo.toml`) and CI checks it.
It is raised only in a minor release, never in a patch release, only when a dependency or a
language feature needs it, and the CHANGELOG says so. It is never raised just to use a new
standard-library function.

## How it is checked

- CI runs `cargo check` on the MSRV, and `clippy`, the tests and the docs with and without
  `--all-features`.
- From 1.0.1 on, `cargo semver-checks` compares the crate with the last published release before
  a release is made. The 1.0.0 release itself is the first baseline.
