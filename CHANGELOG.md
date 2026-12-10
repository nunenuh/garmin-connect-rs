# Changelog

## v0.5.0: health and training metrics (reads)

- 22 new reads, none in the JavaScript library (see the README table): HRV, stress, Body Battery
  and its events, respiration, SpO2, Health Status, Training Readiness, Training Status
  (aggregated and daily), training load balance, VO2 max (span and latest), race predictions,
  Endurance Score, Hill Score, fitness age, heart rate zones, power zones, cycling FTP, lactate
  threshold and critical swim speed. Paths confirmed against a real account
  (`docs/endpoints.md`).
- 20 of them have a `*_typed` form returning structs (`HrvData`, `TrainingReadiness`,
  `RacePredictions`, ...) generated from shapes recorded by a read-only probe (key names and
  kinds only, `tools/shapes`, `tools/gen_shapes.mjs`). `get_max_metrics` and
  `get_critical_swim_speed` have none.
- `examples/probe.rs`: a read-only probe that prints the status and shape of candidate paths
  and can write the shapes.
- New error `MissingDisplayName`, for a profile without a display name.
- No change to the 33 ported methods.

## v0.4.1: ready for crates.io (first uploaded as 0.5.0)

- First crates.io release. Same code as v0.4.0; the package leaves out the capture tools and
  golden files, and `Cargo.toml` links the docs.

## v0.4.0: full port

- Daily data: `get_steps`, `get_sleep_data`, `get_sleep_duration`, `get_heart_rate`,
  `get_daily_weight_data`, `get_daily_weight_in_pounds`, `get_daily_hydration` (ounces),
  `get_golf_summary`, `get_golf_scorecard`; and the two writes `update_weight` and
  `update_hydration_log_ounces`.
- Date helpers (`garmin_connect::dates`) ported with their JavaScript time-zone behaviour,
  checked against Node over three process zones and DST edges.
- Typed responses: 52 structs generated from the original's TypeScript declarations
  (`garmin_connect::types`) and 15 `*_typed` methods; `Error::Typed` names the type and the path
  of a mismatch. Found against a real account that two declarations are wrong
  (`countActivities` answers a list; heart-rate samples are `[timestamp, bpm]` pairs).
- All 33 members of the original's `GarminConnect` class have a Rust counterpart (a test checks
  it against the pinned library's prototype).
- One more intended difference: `update_weight` requires the time zone.
- Checked against golden captures of garmin-connect 1.6.2. Real-account runs were reads only
  (`examples/daily.rs`, `examples/typed.rs`); `update_weight`, `update_hydration_log_ounces`,
  `upload_activity` and `delete_activity` are verified by captures only.
- Test fix: the fake server is kept alive for the whole test (a race made CI flaky).

## v0.3.0: workouts

- Workouts: `get_workouts`, `get_workout_detail`, `delete_workout`, `add_workout`
  (`Workout::Running` or `Workout::Detail`) and `add_running_workout`.
- Ported as the original does them: the Running template key order, `Math.round` ties,
  the default description `Added by garmin-connect for Node.js`, and an invalid Running
  posted under a `data` key (copied for parity).
- Checked against golden captures of garmin-connect 1.6.2 and by a round trip on a real
  account (`examples/workouts.rs`: add a test workout, read it back, delete it, confirm).

## v0.2.0: activities

- Activities: `get_activities`, `get_activity`, `count_activities`, `delete_activity`,
  `download_original_activity_data` (ZIP, TCX, GPX, KML) and `upload_activity` (FIT, GPX, TCX).
- `get_user_settings`.
- Request options: `get_with_query` (axios-style encoding), `get_bytes`, `post_multipart`.
- Intended differences, all in the README: an upload that gets a 401 is re-sent after the
  refresh (the original hangs); a file with a mime-known extension other than fit/gpx/tcx is
  sent as `application/octet-stream`.
- Checked against golden captures of garmin-connect 1.6.2 and by a read-only run against a
  real account (`examples/activities.rs`).

## v0.1.0: core

- SSO login, OAuth1 → OAuth2 exchange and refresh, token files, `get_user_profile`,
  authenticated `get` / `post` / `put` / `delete`.
