# Changelog

## v0.7.0: wellness summaries and ranges (reads)

- 18 new reads, none in the JavaScript library (see the README table): the day's summary, floors
  and movement; daily series (`DailyStat`), weekly series (`WeeklyStat`), weekly intensity minutes
  and monthly steps; sleep stats, sleep scores and naps; weigh-ins, body composition, the latest
  weight and blood pressure; lifetime totals, activity stats per period (`StatsAggregation`) and
  the metrics that exist; and the resting heart rate per day. Paths confirmed against a real
  account (`docs/endpoints.md`).
- `*_typed` forms of 16 of them, from shapes recorded by the read-only probe. Naps and the list of
  activity-stat metrics have none. The per-activity-type `stats` of `ActivityStatsEntry` is a
  `Value`, because its keys are the account's activity types.
- Not added, because Garmin has no path for them (404, 403 or 500): a heart rate series per day or
  week, weekly and monthly stress variants, a separate sleep scores path and a separate averages
  read. Sleep scores are taken from the sleep stats; lifetime totals and averages come from the
  fitness stats service.
- No change to the 33 ported methods.

## v0.6.1: README

- The README's usage snippet said `garmin-connect = "0.4"`, which does not resolve to this
  version; it says `"0.6"`. It now also says how the extension reads were checked, that they have
  typed forms, and what the roadmap is. No code change.

## v0.6.0: activity detail (reads)

- 16 new reads, none in the JavaScript library (see the README table): `search_activities`
  (paging, type, dates, name, order), `get_adjacent_activities`, `get_activity_details`,
  `get_activity_polyline`, splits, typed splits, laps, split summaries, heart rate and power time
  in zones, weather, gear, exercise sets, the personal records set in an activity, and the
  activity and event types. Paths confirmed against a real account (`docs/endpoints.md`).
- `*_typed` forms of all 16, from shapes recorded by the read-only probe (`tools/shapes`,
  `tools/gen_shapes.mjs`). `search_activities_typed` returns `ActivitySummary`.
- Not added, because Garmin has no path for them (every candidate answered 404 or 500): a
  separate map-details read and activity segments. The polyline is read from the details, and an
  activity's personal records are picked from the full list.
- The probe records richer shapes (an activity with GPS, a strength activity) and no longer lets
  a narrower call replace a wider one's shape.
- No change to the 33 ported methods.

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
