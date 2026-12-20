# Changelog

## v1.3.0
Additive: one way to build a client from a session you already hold, and two methods. Nothing that exists changes (`cargo semver-checks` against 1.2.0).

- **`GarminConnect::session_builder(access_token, display_name, profile_id)`** returns a `Builder` (so `base_urls`, `time_zone`, `rate_limit_retries`, `request_timeout` all apply), and **`GarminConnect::from_access_token(access_token, display_name, profile_id)`** is `session_builder(..).build()`. The client holds an `OAuth2` token made of only the access token and sends exactly `Authorization: Bearer <access_token>`. The name and the id are kept as the profile would give them, so `get_user_summary`, `get_gear_list`, `get_race_predictions`, `get_personal_records`, `get_sleep_data_for_user`, `get_heart_rate_for_user` and the other name- or id-keyed methods read no profile first. There is no `OAuth1` token, so nothing refreshes: a 401 comes back as the error (`Error::Http`, "ERROR: (401) ...") with no extra request. Replacing the tokens (`load_token`, `login`, ...) drops the name and the id, as before. A client with an `OAuth1` token still refreshes on a 401, and now a client with no `OAuth1` token no longer fetches the OAuth consumer before failing.
- **`get_user_settings_no_slash()`**: `GET /userprofile-service/userprofile/user-settings` with no trailing slash. `get_user_settings` is unchanged and keeps the slash, as the original does.
- **`add_weigh_in_raw(body)`**: `POST /weight-service/user-weight` with `body` exactly as given. `add_weigh_in` still builds Garmin's payload (adds `date` and `sourceType`). Fake-server tested only.
- `get_user_settings_no_slash` ran on a real account (same 6 keys as `get_user_settings`).
- Tests: `tests/exact_targets.rs` sends every target a Rust backend compares against a recording from a seeded client and checks method, path, raw query, the `Bearer` header and that nothing else is sent.

## v1.2.0
Additive: one new method, nothing else changes (`cargo semver-checks` against 1.1.0).

- **`day_instant(day: &str) -> Result<DateTime<Utc>>`**: turns a `YYYY-MM-DD` string into the instant at noon of that calendar day in the client's zone (the process zone, or the one from `Builder::time_zone`), so a caller that keeps its days as text can pass `Some(gc.day_instant("2025-12-09")?)` to any date-taking method and get exactly that day, in any zone and across a clock change. The text must be a real date written as `YYYY-MM-DD`; anything else is `Error in dayInstant: ...`. A method that sends a time of day (`add_weigh_in`, `update_weight`, the naps) still takes the instant of the entry.

## v1.1.0
Additive: new methods, one builder option, and two fixes that change what a write sends. Everything in 1.0.x keeps its signature (`cargo semver-checks` against 1.0.1 passes).

- **`get_sleep_data_for_user(date, non_sleep_buffer_minutes)`**: `GET /wellness-service/wellness/dailySleepData/{displayName}?date=&nonSleepBufferMinutes=`, the sleep request Garmin Connect's own page sends. `get_sleep_data` is unchanged and still reads `/sleep-service/sleep/dailySleepData`. The answer is returned as it is (an empty day is an empty string). Run on a real account.
- **`get_heart_rate_for_user(date)`**: `GET /wellness-service/wellness/dailyHeartRate/{displayName}?date=`. `get_heart_rate` is unchanged and sends no name, as the original does. `docs/endpoints.md` said it did; that is corrected. Run on a real account.
- **`put_activity_raw(activity_id, body)`**: `PUT /activity-service/activity/{id}` with `body` exactly as given. `update_activity` still adds `activityId` and checks the keys. Run on a real account (a no-op edit).
- **`Builder::time_zone("UTC")`**: the zone in which a `DateTime<Utc>` becomes a calendar day. The default is the process's zone, as before, so nothing changes unless you set it; set it on a server instead of relying on `TZ`. An unknown name fails in `build()` with `Error::InvalidTimeZone`.
- **Fix: the kept `displayName` and `profileId` belong to the tokens.** They were read once and kept for the life of the client, so after `load_token`, `load_token_by_file`, `login`, `login_with` or `resume_login` for another account, name- and id-keyed reads and writes (personal records, race predictions, gear, naps, the daily summary, ...) used the previous account's name and id. They are now read again after the tokens are replaced. A token refresh keeps them. A call that was already in flight when the tokens were replaced may still use the old ones.
- **Behaviour change: `update_weight`'s `dateTimestamp`** is the wall clock of the given zone whatever zone the process runs in. It was shifted in any process that was not in UTC (the instant 2026-12-11T20:00Z for `Asia/Tokyo` was sent as `2026-12-11T11:00:00.000` from a Tokyo process, not `2026-12-12T05:00:00.000`, and Garmin filed the weigh-in on the wrong day). In a UTC process nothing changes. The original JavaScript library has the shift; `docs/from-javascript.md` lists the difference. `add_weigh_in` was never affected.
- **Behaviour change: `update_hydration_log_ounces`'s `timestampLocal`** is the wall clock in the same zone as `calendarDate` (the client's local zone). It was the UTC time, and Garmin files an entry by that time, so east of UTC an entry made between local midnight and the offset landed on the day before. In a UTC process nothing changes.
- Docs: `docs/endpoints.md`, `docs/from-javascript.md`, `docs/guide.md` and `docs/real-account.md` updated; the README counts are 98 reads and 61 writes.


## v1.0.1
**No change to the public API** (`cargo semver-checks` runs in CI against the latest release). This release is about trust: protected `main`, code scanning, a tag-driven release workflow, docs and community files. It is the first release built and published by the release workflow: trusted publishing, attested build, SBOM and `.crate` on the GitHub release, signed tag (see `docs/releasing.md`).

- A `release` workflow builds from a version tag, checks the tag against `Cargo.toml`, writes an SBOM, attests the build and publishes with trusted publishing; `docs/releasing.md` says how to verify a release. Needs the owner's crates.io trusted-publisher setting before the first tagged run.
- `deny.toml` gives a review date for each accepted advisory, and `docs/stability.md` says what replacing `chrono` and `chrono-tz` would cost. CodeQL runs on every push and weekly; Dependabot security updates are on.
- `LICENSE` is the plain MIT text with both copyright lines, so GitHub recognises it as MIT; the prose about the original library moved to a new `NOTICE` file. No change to the licence terms or the API.
- CI: a `semver` job runs `cargo semver-checks` against the latest release on crates.io, and an
  OpenSSF Scorecard workflow publishes the repository's score (4.6 of 10 at first run, 6.0 after branch protection, CodeQL and Dependabot; the README
  says what lowers it). Dependabot watches cargo and Actions; `tools/golden` is left out on purpose. CodeQL (Rust) runs on every push and pull request and weekly;
  `main` is protected (the CI checks must pass, no force-push or deletion).

## v1.0.0: stable API (2026-12-11)

The first stable release. From here the ported methods, the 96 extension reads, the 46 verified
writes and the main types follow semver (`docs/stability.md` says what that covers and what it does
not), and the MSRV is 1.88, raised only in a minor release. If you are upgrading from 0.10.0, read
the "Breaking" entries below: the changes are small and mostly make a type `#[non_exhaustive]` or
name a time zone.

What 1.0.0 is, in one line each: 33 of 33 methods of the JavaScript library, 96 extension reads
(75 typed), 60 extension writes (46 run on a real account, reverted and swept for leftovers; 14
behind `unverified-writes`), 98% line coverage, pedantic clippy, `unsafe` forbidden, `cargo deny`
clean (two accepted advisories, both about chrono, see `docs/stability.md`).


- **Breaking, before 1.0:** `delete_weigh_in`, `delete_blood_pressure` and `delete_nap` take the
  time zone of the entry (`delete_weigh_in(pk, instant, "Asia/Jakarta")`), and `set_nap_window`
  reads its day in the zone it already took. They used the process's own zone, and on a server in
  UTC a delete for an evening entry answered 2xx and removed nothing (found on a real account).
- **Checks:** `unsafe` is forbidden (`#![forbid(unsafe_code)]` through `[lints]`), `missing_docs` is
  on, and clippy runs with `pedantic` (the few lints that are switched off say why in `Cargo.toml`).
  `KeySecret` and `SignIn::Ticket` no longer print their values in `Debug`. `deny.toml` checks
  advisories, licences, duplicate versions and sources; CI also builds the docs with warnings as
  errors, runs the tests on Linux, macOS and Windows, checks the MSRV with the committed lock file
  and with a fresh one, looks for unused dependencies, dry-runs `cargo package`, and runs weekly.
  Actions are pinned by commit. The package no longer contains `tests/` (they need the golden
  captures, which were never in it).
- **`chrono` is being wound down** (RUSTSEC-2026-0543, RUSTSEC-2026-0555). 1.x stays on `chrono`
  0.4; a change of date library is a 2.0 matter. See `docs/stability.md`.
- **Extensions, from the pre-1.0 review:** a negative `start` or `limit` is refused before a
  request is made (search, gear activities, goals, training plans, the challenge lists); a day
  that is not in its month (`get_calendar_week(2026, 2, 31, ..)`) is refused; `create_manual_activity`
  checks the time zone, the start time and a duration of at least one minute; the profile's
  `displayName` is percent-encoded where it goes into a path; `Error::Typed::ty` is a `String` and
  names a list as `Vec<ActivityType>` (it kept a stray `>`); gear sport keys are upper-cased as
  ASCII only; the files of `upload_activity_image` and `import_course` are read with `tokio::fs`
  (the `fs` feature of tokio is now on). Garmin accepts `search_activities` with only an end date
  (checked on a real account), so that is documented, not changed.
- **Hardening (from the pre-1.0 review):**
  - `OAuth1Token` and `OAuth2Token` print only their field names in `Debug`, so a logged
    `{:?}` of a client's tokens no longer shows a secret.
  - `Error::Transport` holds a `TransportError` (not `reqwest::Error`), so the HTTP library is not
    in the API; `Error::Transport` and `Error::Json` now have a `source()`. The request URL is
    left out of every text, checked by a test.
  - Token files are written to a new file with mode `0600` and renamed into place (before they
    were written first and `chmod`ed after, and a crash could leave half a file).
  - A token directory that is a symlink to a directory is accepted; a failed `load_from_dir`
    leaves the tokens as they were (it used to leave a new OAuth1 token beside an old OAuth2 one).
  - The `Authorization` header is marked sensitive; a `FilePart` content type cannot carry a line
    break into the next header; an OAuth consumer without a key or secret is refused
    (`No OAUTH_CONSUMER`); `Builder::domain` keeps the consumer URL set before it.
- **Breaking, before 1.0:** `NewGear`, `GearEdit`, `GearStatus`, `WeightUnit` and `Tokens` are
  `#[non_exhaustive]`; build `GearEdit` with `GearEdit::new().name("x")...`, add options to
  `NewGear::new(..)` with its methods (`.notes(..)`, `.usage_type(..)`, ...), and build `Tokens`
  with `Tokens::new(oauth1, oauth2)`. `ExportFileType::as_str` takes `self` and is `const`.
  `types::UnknownFields` is sealed. `chrono` and `serde_json` are re-exported. `Builder` is
  `#[must_use]`.
- The 1.x promise is written down in `docs/stability.md` (and summarised in the README): what
  semver covers, what it does not (the `unverified-writes` feature, hidden modules, the fields of
  typed response structs, what Garmin sends), and the MSRV rule (1.88, raised only in a minor
  release). `cargo semver-checks` against 0.10.0 reports 8 breaking changes, all of them from the
  items in this section (the gate, the hidden modules, `non_exhaustive`, the `InMethod` field); it
  becomes a release check from 1.0.1 on, with 1.0.0 as its baseline.
- A guide on docs.rs (`docs/guide.md`, shown as the crate documentation): login and token reuse,
  the two-step MFA login, reads and day arguments, typed responses, errors and `Error::cause`,
  rate limits, testing against a fake server, and the writes. Its code is compiled by `cargo
  test --doc`; the part about the writes is only there with `unverified-writes`.
- The modules `auth`, `dates`, `http`, `oauth1` and `sso` are hidden from the docs: they stay
  `pub` so the tests and examples can reach the sign-in and request internals, but they are not
  part of the stable API. Everything a caller needs is at the crate root (`FilePart`,
  `LoginOutcome`, `MfaChallenge`, `Urls`, ...), in `clock`, `token` and `types`.
- **Docs rewritten for 1.0.** The README is now a short front page (install, a first program,
  what is covered, "How this is checked" with only checks that run, what is not checked, the
  JavaScript name table). The rest moved: "Dates and time zones" into the guide, "Differences from
  the JavaScript library" into `docs/from-javascript.md`, the table of reads into `docs/reads.md`.
  New: `docs/writes.md` (both generated from the doc comments by `tools/gen_method_docs.py`),
  `docs/architecture.md`, `docs/faq.md`, a docs index, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`,
  `SECURITY.md`, `SUPPORT.md`, and issue and pull request templates. CI has a `coverage` job
  (`cargo llvm-cov`, 98% of lines at the time of writing, failing under 95%).
- A typed read of a day without data fails with `Error::Typed` (Garmin sends an empty body; the
  `Value` form returns `""`). This was already so; it is now in the guide and under test.
- **The error behind `Error in <method>: ...` is kept.** `Error::InMethod` has a new field `source`
  (the variant is now `#[non_exhaustive]`), reachable through `std::error::Error::source` and the
  new `Error::cause()`, so a caller can tell `Error::RateLimited` or an HTTP failure from a bad
  argument. The message text is unchanged.
- **`#[non_exhaustive]` on the public types that may grow**: `ExportFileType`, `GoalStatus`,
  `DailyStat`, `WeeklyStat`, `StatsAggregation`, `Workout`, `Credentials` (use `Credentials::new`),
  `ActivityFilters` (use `ActivityFilters::new()` and its `activity_type`, `sub_activity_type`,
  `start_date`, `end_date`, `ascending` and `search` methods), `http::FilePart` (use
  `FilePart::new`), and every generated response struct, because a regenerated shape can add a
  field. A response struct can still be built with `Default` and field assignment.
- **14 of the 60 extension writes are behind the cargo feature `unverified-writes`, off by
  default, and outside the 1.x semver promise** (the other 46 are always available, see the next
  entry): `set_gear_default`, `set_daily_goal`, `set_sleep_window`, `create_sleep_window` and the
  ten nutrition writes. None of the 14 has run against a real account, so any of them may change
  its arguments or its body in a release without a major bump, until a real-account run has
  confirmed it. Turn them on with `features = ["unverified-writes"]`. The four capture-checked
  writes of the JavaScript port (`update_weight`, `update_hydration_log_ounces`,
  `upload_activity`, `delete_activity`) and every read stay on by default, including the four
  reads the writes need (`get_gear_list_v2`, `get_gear_details_v2`, `get_course_favorites`,
  `convert_activity_to_course`). docs.rs builds with all features.
- **46 of the 60 writes were run against a real account and need no feature**, each with a write, read-back, revert
  and read-back cycle, and the account was swept for leftovers afterwards (`docs/real-account.md`,
  `examples/writes_check.rs`). It found and fixed what the fake server had hidden: Garmin answers
  400 to empty gear notes (now sent as `null`), 415 to a PUT or POST with no body but a form
  `Content-Type` (now sent without one), and refuses the 32-hex photo id as a "UUID" (both forms
  are accepted now); gear activity type keys go out lower-case. 14 did not run: the ten nutrition
  writes (403 on the test account), `set_gear_default` (404, use `activity_type_keys` of
  `update_gear`), `set_daily_goal` (no read shows it) and the two sleep-window writes (a night
  cannot be deleted).
- Correction to the v0.10.0 notes: it said no nutrition request, reads included, was confirmed. The
  day's food log (`get_food_logs`, which `update_food_log` and `delete_food_logs` read first)
  answered 200; only custom foods, custom meals and food search answered 403.

## v0.10.0: writes (fake server only)

- **60 writes, none in the JavaScript library, none run against a real account.** Each follows the
  request python-garminconnect sends (source and paths in `docs/endpoints.md`) and is tested
  against a fake server for its verb, path, query, body bytes (key order included), argument
  checks, error wrapping (`Error in <method>: <message>`) and empty answer (the empty string).
  Treat each as unverified until you have tried it on an account you can spare.
  - Calendar: schedule, unschedule and move a workout or item; create, change and delete events
    and notes.
  - Activities: change fields (name, description, type, favourite), create a manual activity,
    upload and delete a photo.
  - Gear: create, change, retire or re-activate and delete gear; set a default; link and unlink
    gear and an activity.
  - Weigh-ins and blood pressure: add, change and delete.
  - Sleep: notes, naps, and the sleep window of a night.
  - Goals and zones: daily goals, the step goal, heart rate and power zones.
  - Courses: create, change, delete, import a `.gpx`, `.tcx` or `.fit` file, and favourite.
  - Nutrition: log, change, delete and quick-add foods; custom foods and custom meals.
  - Devices: device settings, the primary training device, the primary wearable, and sending
    scheduled workouts to the devices.
- **Four reads they need**, confirmed against a real account: `get_gear_list_v2`,
  `get_gear_details_v2`, `get_course_favorites` and `convert_activity_to_course`.
- A time given to a write is an instant plus an IANA time zone; the body carries the local wall
  clock, the GMT one and the local day. Nutrition writes always take the region, language and time
  of day, where python-garminconnect fills them from the nutrition settings and the profile.
- A `DELETE` is now sent as a real `DELETE` (no `X-Http-Method-Override`), with a JSON body for
  the food-log delete. The original's own `delete` is unchanged.
- Not added: replacing exercise sets, activity dogs, body composition upload, a weigh-in at a given
  time, deleting every weigh-in of a day, and the nutrition calls that need reads Garmin refuses
  (`log_custom_meal`, copy and move logs, favourites, recipes, images, nutrition settings,
  recognize food image). `docs/endpoints.md` lists each.
- The nutrition service answers 403 for the account the reads were checked against, so no nutrition
  request, reads included, was confirmed.
- Correction to v0.9.0: the typed `ActivityGear.date_end` became `Option<String>` (it was
  `Option<Value>` in v0.8.0), a change to a public type that v0.9.0 did not list.
- No change to the 33 ported methods. `GearEdit`, `GearStatus`, `NewGear`, `WeightUnit`,
  `FoodLogEdit`, `FoodSource`, `Locale`, `MealFood`, `NewCustomFood` and `QuickAdd` are new.

## v0.9.0: account objects (reads)

- 36 new reads, none in the JavaScript library (see the README table): gear (list, defaults,
  details, stats, activities), devices (list, one device, settings, sync status, last used,
  primary training device, solar), personal records, badges (earned and available) and badge,
  virtual and ad hoc challenges, goals (`GoalStatus`) and the daily step goal, the calendar (year,
  month, week), training plans and courses, menstrual and pregnancy data, and nutrition (food
  logs, settings, meals). Paths confirmed against a real account (`docs/endpoints.md`, found with
  `examples/probe.rs`); an empty answer is the empty string.
- 23 `*_typed` forms, from shapes recorded by the read-only probe (key names and kinds only). Every
  one was loaded from a real account with no unknown keys. No typed form for what the probe
  account had nothing to record (goals, plans, in-progress and completed challenges, the ad hoc
  history, the menstrual day, summary and pregnancy answers, the nutrition settings) or for
  solar, the primary training device and one course. `tools/gen_shapes.mjs` lets a list and one
  item share a type.
- Not added, because Garmin has no path for them (404, 403 or 400): sensors, effective goals,
  ad hoc challenges available, a plan by id, record types, a scheduled workout by id, food search,
  and the recent, favorites, range and summary reads of nutrition.
- No change to the 33 ported methods; no read writes anything.

## v0.8.0: MFA and robustness

- **Multi-factor login (experimental, fake server only).** `sso::sign_in` tells an MFA page apart
  (the word MFA in the page title, as in garth 0.4.46's embed flow) and returns an `MfaChallenge`.
  `GarminConnect::start_login()` answers `LoginOutcome::LoggedIn` or `LoginOutcome::MfaRequired`;
  `resume_login(&mut challenge, code)` posts the code to `/sso/verifyMFA/loginEnterMfaCode` and
  finishes the login. A wrong code is `Error::MfaCodeRejected` and the challenge takes the new
  CSRF token and cookies, so it can be tried again. The challenge is `serde`-savable (it holds
  cookie values and a token, never the password; `Debug` hides them), so the code can be
  entered in another process. `login()` and `login_with()` keep their signatures; on an MFA
  account `login()` is `Error::MfaRequired` instead of "Ticket not found or MFA". No request
  asks for a code: Garmin sends it on its own. No account with MFA has run this.
- The OAuth1 `mfa_token` Garmin returns is now sent with the OAuth2 exchange (login and refresh)
  as a signed form field, when there is one. A token without one exchanges as before; the
  golden captures are unchanged.
- **Rate limits.** API requests answered with 429 or 427 are retried (3 times by default,
  `Builder::rate_limit_retries`; 1 s doubling up to 30 s, `Builder::rate_limit_backoff`, or
  `Retry-After`), then `Error::RateLimited { status, retry_after_secs }`. The sign-in, the code
  check and the token refresh are never retried. Cloudflare and TLS-fingerprint blocking is out
  of scope (README).
- `garmin.cn`: tests pin that every URL is the `garmin.com` one with the host swapped and that no
  other source names a Garmin host. No code change; nothing was run against China's servers.
- No change to the 33 ported methods.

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
