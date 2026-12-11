# garmin-connect-rs

[![crates.io](https://img.shields.io/crates/v/garmin-connect.svg)](https://crates.io/crates/garmin-connect) [![docs.rs](https://img.shields.io/docsrs/garmin-connect)](https://docs.rs/garmin-connect)

> **Unofficial.** Not affiliated with, endorsed by, or supported by Garmin Ltd.
> "Garmin" and "Garmin Connect" are trademarks of Garmin Ltd. This crate talks to
> undocumented endpoints that Garmin can change at any time.

A Rust client for Garmin Connect, ported from the JavaScript library
[`garmin-connect`](https://github.com/Pythe1337N/garmin-connect) **v1.6.2** (MIT).

## Status

`v0.10.x` (on crates.io) is a **full port**: every member of the JavaScript
library's `GarminConnect` class has a Rust counterpart (33 of 33; a test reads the list from the
pinned library and fails if one is missing). It covers:

- SSO login with username + password (as the original; an account with multi-factor login can
  use the two-step `start_login` / `resume_login`, **experimental**, see "Extensions")
- OAuth1 → OAuth2 token exchange and refresh
- token export/import, including the same `oauth1_token.json` / `oauth2_token.json`
  files the JavaScript library writes, so existing sessions keep working
- `get_user_profile`, `get_user_settings` and authenticated `get` / `post` / `put` / `delete`
- activities: list, get, count, delete, download the original file (ZIP, TCX, GPX, KML), upload (FIT, GPX, TCX)
- workouts: list, detail, add (running template or any detail), delete
- daily data: steps, sleep (and its duration), heart rate, weight (and in pounds), hydration, golf
- logging: `update_weight`, `update_hydration_log_ounces`
- request options: query parameters, raw bytes and multipart uploads
- typed responses: `*_typed` methods that return structs generated from the original's
  TypeScript declarations (see "Typed responses")
- extensions beyond the original: 96 reads (health and training metrics, activity search and
  detail, daily and weekly statistics, sleep, weight and blood pressure, lifetime totals, gear,
  devices, personal records, badges and challenges, goals, the calendar, training plans and
  courses, menstrual data and nutrition), 75 of them with typed forms (see "Extensions"), and 60
  writes (the calendar, activities, gear, weigh-ins and blood pressure, sleep, goals and zones,
  courses, nutrition and devices) (46 always available, having run against a real
  account; 14 behind the `unverified-writes` cargo feature because they have not; see "Writes")

How far each part is checked: every request is compared with golden captures of the real
JavaScript library (garmin-connect 1.6.2) against a fake server, and the reads were also run
against a real account. **The writes** (`update_weight`, `update_hydration_log_ounces`,
`upload_activity`, `delete_activity`) have been checked against the captures only, not against a
real account. The extension reads have no original to capture: each has a fake-server test for its
request and answer, its path was confirmed with a read-only probe of a real account, and its
typed form was loaded from a real account (nothing was written). **Of the 60 extension writes, 46 have
run against a real account** (each written, read back, reverted and read back again, see
`docs/real-account.md`) and **14 have only run against a fake server**: the ten nutrition writes
(403 on the test account), `set_gear_default`, `set_daily_goal` and the two sleep-window writes.
Each follows the request python-garminconnect sends and is also tested for its verb, path,
query, body bytes, error and empty answer, so try one on an account you can spare before you
rely on it. **The multi-factor login has
only run against a fake server**: its requests follow garth 0.4.46's sign-in, and no account with
MFA has tried it, so treat it as experimental. The `garmin.cn` domain is checked by how every
request is built (each URL is the `garmin.com` one with the host swapped), not by an answer from
China's servers. The 429/427 backoff is tested against a fake server too.

## Usage

```toml
[dependencies]
garmin-connect = "0.10"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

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

`GarminConnect::builder(credentials)` sets the request timeout (default 45 s), the
refresh deadline (default 90 s), other hosts, or a fixed clock for tests.
`examples/login.rs` is a runnable version that reads `GARMIN_EMAIL`,
`GARMIN_PASSWORD` and `GARMIN_TOKEN_DIR`; `examples/activities.rs` is a read-only check of the
activity methods and `examples/workouts.rs` a round trip that adds a test workout, reads it
back and deletes it (both print only counts, ids and pass/fail).
`examples/daily.rs` reads steps, sleep, heart rate, weight, hydration and golf (printing only
pass/fail) and `examples/typed.rs` loads each read as its typed struct (printing only `ok` or the
path of a mismatch). Neither writes anything.

## Extensions (beyond the JavaScript library)

These have no counterpart in the original, so they are not part of the parity table above. Each
path was confirmed against a real account (`docs/endpoints.md`, found with `examples/probe.rs`).
They return a `serde_json::Value` (most also have a `*_typed` form, see "Typed responses"); errors
read `Error in <method>: <message>`. Each is checked by
a test against a fake server, and its path was read once from a real account (reads only; the writes
are in their own section below).

| Method | Reads |
|---|---|
| `get_hrv_data(date)` | heart-rate variability for the night |
| `get_stress_data(date)` | the day's stress levels |
| `get_body_battery(start, end)` / `get_body_battery_events(date)` | Body Battery reports and the events behind them |
| `get_respiration_data(date)` / `get_spo2_data(date)` | breathing rate and blood oxygen for the day |
| `get_health_status(date)` | the Health Status summary |
| `get_training_readiness(date)` / `get_training_status(date)` / `get_daily_training_status(date)` / `get_training_load_balance(date)` | Training Readiness, Training Status (aggregated and per device) and the four-week load balance |
| `get_max_metrics(start, end)` / `get_max_metrics_latest(date)` | VO2 max entries over a span, and the latest VO2 max |
| `get_race_predictions()` | 5K, 10K, half marathon and marathon predictions (reads the profile once for its display name) |
| `get_endurance_score(start, end)` / `get_hill_score(start, end)` | Endurance Score and Hill Score over a span |
| `get_fitness_age(date)` | fitness age and its components |
| `get_heart_rate_zones()` / `get_power_zones()` | zones per sport |
| `get_cycling_ftp()` / `get_lactate_threshold()` / `get_critical_swim_speed(date)` | latest FTP, lactate threshold and critical swim speed |
| `search_activities(start, limit, filters)` | one page of the activity list, narrowed by type, dates, name and order (`ActivityFilters`) |
| `get_adjacent_activities(id)` | the previous (older) and next (newer) activity |
| `get_activity_details(id, max_chart, max_poly)` / `get_activity_polyline(id, max_points)` | the metric series, and the GPS track (`null` without GPS; read from the details, Garmin has no path for it) |
| `get_activity_splits(id)` / `get_activity_typed_splits(id)` / `get_activity_laps(id)` / `get_activity_split_summaries(id)` | an activity's splits, splits by kind, laps, and the summary per kind |
| `get_activity_hr_in_zones(id)` / `get_activity_power_in_zones(id)` / `get_activity_weather(id)` / `get_activity_gear(id)` | time in each heart rate and power zone, the weather at the start, and the gear used |
| `get_activity_exercise_sets(id)` / `get_personal_records_for_activity(id)` | the sets of a strength activity, and the personal records set in an activity (picked from the full list; there is no segments read, Garmin has no path for it) |
| `get_activity_types()` / `get_activity_event_types()` | the activity types and event types Garmin knows |
| `get_user_summary(date)` / `get_floors(date)` / `get_daily_movement(date)` | the day's totals, floors climbed, and steps per interval (reads the profile once for its display name) |
| `get_daily_stats(stat, start, end)` | one entry per day for a series (`DailyStat`: steps, stress, hydration, intensity minutes, calories, floors, Body Battery, respiration); no heart rate series, Garmin has none |
| `get_weekly_stats(stat, end, weeks)` / `get_weekly_intensity_minutes(start, end)` / `get_monthly_steps(end, months)` | weekly series (`WeeklyStat`: steps, stress, floors, calories, hydration), weekly intensity minutes with the goal, and monthly steps; Garmin has no weekly heart rate |
| `get_sleep_stats(start, end)` / `get_sleep_scores(start, end)` / `get_naps(date)` | sleep per night with averages, the score of each night (taken from the stats: Garmin has no scores path), and the day's naps |
| `get_weigh_ins(start, end)` / `get_body_composition(start, end)` / `get_latest_weight(date)` / `get_blood_pressure(start, end)` | weigh-ins over a range, the daily summaries with body fat, water, bone and muscle mass, the latest weight, and blood pressure measurements |
| `get_lifetime_totals(metrics, group_by_type)` / `get_activity_stats(aggregation, start, end, metrics, type, group_by_type)` / `get_activity_stats_metrics()` | totals and averages of your activities: `{count, sum, avg, min, max}` per metric, per day, week, month, year or for all time (`StatsAggregation`), optionally per activity type; and which metrics exist |
| `get_rhr_daily(start, end)` | the resting heart rate of each day (reads the profile once for its display name) |
| `get_gear_list()` / `get_gear_defaults()` / `get_gear_details(uuid)` / `get_gear_stats(uuid)` / `get_gear_activities(uuid, start, limit)` | all gear (each entry's `uuid` is what the others take), the default gear per activity type, one piece of gear, the activities and distance logged with it, and one page of the activities that used it (the list and the defaults read the profile once for its id) |
| `get_devices()` / `get_device(id)` / `get_device_settings(id)` / `get_device_sync_status(id)` / `get_last_used_device()` / `get_primary_training_device()` / `get_device_solar(id, start, end)` | registered devices (each `deviceId` is what the others take), one device, its settings, when it last uploaded and downloaded, the device that last uploaded, the primary training device with the wearable and registered lists, and a solar device's days; Garmin has no sensors path |
| `get_personal_records()` | the personal records, each with the activity that set it (reads the profile once for its display name; `get_personal_records_for_activity` above picks one activity's) |
| `get_earned_badges()` / `get_available_badges(include_exclusive)` | the badges earned, and every badge there is |
| `get_available_badge_challenges(start, limit)` / `get_in_progress_badge_challenges(..)` / `get_completed_badge_challenges(..)` / `get_available_virtual_challenges(..)` / `get_in_progress_virtual_challenges(..)` / `get_ad_hoc_challenge_history()` | badge, virtual and ad hoc challenges (Garmin counts pages from `start = 1`; it answers 400 to the available ad hoc ones, so there is no read for them) |
| `get_goals(status, start, limit)` / `get_steps_goal(date)` | your goals by status (`GoalStatus`: active, future, past; Garmin counts from `start = 1`), and the daily step goal in force on a day (taken from the steps series; Garmin has no effective-goals path) |
| `get_calendar_year(year)` / `get_calendar_month(year, month)` / `get_calendar_week(year, month, day, monday_start)` | the calendar: the year's summary, and a month's or week's items (activities, scheduled workouts, weigh-ins, naps; each has an `itemType`). Months are 1 to 12 here; Garmin counts from 0 and this converts |
| `get_training_plans(start, limit)` / `get_courses()` / `get_course(id)` | your training plans (empty on the probe account), your courses and one course (Garmin has no path for a plan by id that answered) |
| `get_gear_list_v2(start, limit)` / `get_gear_details_v2(uuid)` | gear as the newer service lists it (the dashed `uuid` that the gear writes take), and one piece of it |
| `get_course_favorites()` / `convert_activity_to_course(activity_id)` | the courses marked as favourite, and an activity's track as a course object that is not saved yet (what `create_course` takes) |
| `get_menstrual_day(date)` / `get_menstrual_summary(date)` / `get_menstrual_calendar(start, end)` / `get_pregnancy_snapshot()` | menstrual cycle and pregnancy data (an empty string where nothing is logged; only the calendar has a typed form, `get_menstrual_calendar_typed`: the probe account had nothing in the others to record) |
| `get_food_logs(date)` / `get_nutrition_settings(date)` / `get_meals(date)` | nutrition logs, settings and meals of a day (food search is 403 and the recent, favorites, range and summary paths are 404, so they are not wrapped; `get_food_logs_typed` and `get_meals_typed` are typed, the settings are not: the probe account's answer was empty) |
| `start_login()` / `resume_login(&mut challenge, code)` | **experimental** two-step login for an account with MFA: `start_login` answers `LoginOutcome::MfaRequired(MfaChallenge)` (Garmin sends the code by email or SMS), `resume_login` checks the code (a wrong one is `Error::MfaCodeRejected` and the challenge can be used again) and finishes the login; the challenge is `serde`-savable, so the code can be entered in another process; `login()` on an MFA account is `Error::MfaRequired` |

## Dates and time zones

A day argument is an `Option<DateTime<Utc>>`, and `None` means now. The day it names is the
**local calendar day** of the instant in the client's clock zone (the process's zone, unless
`Builder::clock` sets another), as in the JavaScript original; the same rule holds for every read
and for the writes that take a day (calendar, nutrition, goals, sleep notes). A write that sends a
time of day (a weigh-in, a blood pressure reading, a nap or a night's sleep) takes an explicit IANA
`time_zone` as well, because its body holds the local wall clock, the GMT one and the local day;
`update_weight` requires the zone for the same reason.

## Typed responses

Every method returns a `serde_json::Value`, so nothing is lost. The methods that have a
declared return type in the original's TypeScript also come in a `*_typed` form
(`get_heart_rate_typed`, `get_sleep_data_typed`, `get_activities_typed`, ...) that returns the
struct (`HeartRate`, `SleepData`, `IActivity`, ...) in `garmin_connect::types`. The structs are
generated from the original's declarations (`node tools/gen_types.mjs`), with the original's
names. Every field is optional, unknown keys are kept in `extra`, and a response that does not
fit is an `Error::Typed` that names the type and the path of the mismatch.

Two lossy points, on purpose: a `null` reads as an absent field and is left out when the struct
is written back, and a field the declaration types as `unknown` is a `Value`. Two places where
a real account contradicts the declaration are read as plain values: `HeartRate.heartRateValues`
(Garmin sends `[timestamp, bpm]` pairs, the declaration says objects), and `countActivities`
has no typed form (Garmin sends a list, the declaration says an object).

The extension reads (health and training metrics, listed above) have typed forms too:
`get_hrv_data_typed`, `get_training_readiness_typed`, `get_race_predictions_typed`,
`get_heart_rate_zones_typed`, and so on. The original declares no types for them, so their
structs (`HrvData`, `TrainingReadiness`, `RacePredictions`, ...) come from the shape of what a
real account's answers hold, recorded by a read-only probe (key names and kinds, never values:
`tools/shapes`, `node tools/gen_shapes.mjs`). Every field is optional, a gap in a series is an
`Option`, and unknown keys are kept in `extra`. Before a day has data Garmin answers with an
empty body, which is an `Error::Typed`; the `Value` method returns the empty answer instead.
`get_max_metrics` (a span) and `get_critical_swim_speed` (a bare number) have no typed form.
The activity reads have typed forms too (`search_activities_typed`, `get_activity_details_typed`,
`get_activity_laps_typed`, ...), from shapes recorded the same way; the splits and the laps share
`ActivityLaps`, and the heart rate and power time in zones share `ActivityZoneTime`.
`get_activity_polyline_typed` is `None` for an activity without GPS.
The wellness reads have typed forms as well (`get_user_summary_typed`, `get_daily_stats_typed`,
`get_sleep_stats_typed`, `get_weigh_ins_typed`, `get_lifetime_totals_typed`, ...); the weekly and
monthly series share `WeeklyStatEntry`, and the activity totals (`ActivityStatsEntry`) keep their
per-activity-type `stats` map as a `Value`, because its keys are the account's activity types.
`get_naps` and `get_activity_stats_metrics` have no typed form.
The account reads have typed forms too: gear (`get_gear_list_typed`, `get_gear_stats_typed`, ...),
devices (`get_devices_typed`, `get_device_settings_typed`, ...), `get_personal_records_typed`, badges
and available challenges, the calendar (`get_calendar_year_typed`, `_month_`, `_week_`),
`get_training_plans_typed`, `get_courses_typed`, `get_menstrual_calendar_typed`, `get_food_logs_typed`
and `get_meals_typed`. A piece of gear and a list of gear share `ActivityGear`, a device and the
list of devices share `Device`, and the earned and available badges share `Badge`. No typed form
for what the probe account had nothing to record (goals, the in-progress and completed challenges,
the ad hoc history, the plans list) or for `get_device_solar`, `get_primary_training_device` and
`get_course`.

## Writes (beyond the JavaScript library)

60 methods. **46 are always available** and inside the 1.x semver promise: each ran against a
real account. **14 are behind the cargo feature `unverified-writes`**, which is **off by default**
and outside the promise (a write can change its arguments or its body in any release until a
real-account run has confirmed it):

```toml
garmin-connect = { version = "1", features = ["unverified-writes"] }
```

The 14 are `set_gear_default`, `set_daily_goal`, `set_sleep_window`, `create_sleep_window` and
every nutrition write (`log_food` down to `delete_custom_meal`). Each write follows the request python-garminconnect sends (`docs/endpoints.md` names the source
and the path) and is checked against a fake server: its verb, path, query and body bytes, its
error and its empty answer. The 46 also ran against a real account (`examples/writes_check.rs`: write, read
back, revert, read back; `docs/real-account.md` has the list and what it found). The 14 did not:
the ten nutrition writes (403 on the test account), `set_gear_default` (404), `set_daily_goal`
and the two sleep-window writes. Treat those as unverified, and try any write on an account you
can spare. Errors read
`Error in <method>: <message>`; an empty 2xx answer is the empty string. Ids are positive: `0` is
rejected before any request.

| Method | Writes |
|---|---|
| `schedule_workout(id, date)` / `unschedule_workout(scheduled_id)` / `move_calendar_item(item_type, id, date, item)` | put a workout on a day of the calendar (the answer has the id of the scheduled entry), take it off again, and move a calendar item to another day |
| `create_calendar_event(&event)` / `update_calendar_event(id, &event)` / `delete_calendar_event(id)` | race and goal events on the calendar, from a full event object |
| `create_calendar_note(date, name, content)` / `update_calendar_note(id, date, name, content)` / `delete_calendar_note(id)` | notes on a day of the calendar |
| `update_activity(id, &fields)` / `set_activity_name(id, title)` / `set_activity_description(id, text)` / `set_activity_type(id, type_id, type_key, parent_type_id)` / `set_activity_favorite(id, bool)` | change an activity's fields (the id goes into the body as a string, as python-garminconnect sends it) |
| `create_manual_activity_from_json(&payload)` / `create_manual_activity(start, time_zone, type_key, distance_km, duration_min, name)` | create a private activity by hand |
| `upload_activity_image(id, path)` / `delete_activity_image(id, image_id)` | add a `.jpg`, `.jpeg` or `.png` photo to an activity (the answer has its `imageId`), and remove one |
| `create_gear(&NewGear)` / `update_gear(uuid, &GearEdit)` / `set_gear_status(uuid, GearStatus)` / `delete_gear(uuid)` | create gear, change fields of it (reads it, changes the fields, sends the whole object back, as Garmin wants, and returns it read again), retire or re-activate it, delete it. Take the dashed uuid from `get_gear_list_v2(start, limit)` (and read one with `get_gear_details_v2(uuid)`); both reads were confirmed against a real account |
| `set_gear_default(activity_type, uuid, bool)` / `add_gear_to_activity(uuid, id)` / `remove_gear_from_activity(uuid, id)` | default gear per activity type (the older call: it takes the undashed uuid of `get_gear_list` and does not find gear made through v2), and link or unlink gear and an activity |
| `add_weigh_in(weight, WeightUnit, when, time_zone)` / `delete_weigh_in(sample_pk, date)` | add a weigh-in in kilograms or pounds (`when` is an instant, `None` is now; `time_zone` an IANA name, because the body has the local wall clock, the GMT one and the local day), and delete one. Body composition is a FIT file upload in python-garminconnect and is not added |
| `set_blood_pressure(systolic, diastolic, pulse, when, time_zone, notes)` / `update_blood_pressure(&measurement, notes)` / `delete_blood_pressure(version, date)` | add a reading (70 to 260, 40 to 150, pulse 20 to 250), change a reading's note (Garmin keeps only the note), delete a reading by its `version` |
| `set_daily_goal(goal_type, value, date)` / `set_steps_goal(steps, date)` | a daily wellness goal (`INTENSITY_MINUTES`, `FLOORS_CLIMBED`, `HYDRATION` in ml, `WEIGHT_GRAMS`; upper-cased), and the step goal (it reads the day's goal, changes it and sends it back; `None` or `0` go back to the automatic goal) |
| `update_heart_rate_zones(&zones)` / `update_power_zones(&zones)` | write the zones of one or more sports; each zone object is shaped like the read gives it, so read, change and pass the changed sports |
| `create_course(&course)` / `update_course(id, &course)` / `delete_course(id)` / `set_course_favorite(id, bool)` / `import_course(path)` | create a course from a full course object (take one from `convert_activity_to_course(activity_id)`, which reads an activity's track as an unsaved course, and was confirmed against a real account, as was `get_course_favorites()`), replace or delete one, mark or unmark a favourite, create one from a `.gpx`, `.tcx` or `.fit` file |
| `log_food(...)` / `update_food_log(date, log_id, &FoodLogEdit)` / `delete_food_logs(date, &[log_id])` / `quick_add_food(date, meal_id, time, &QuickAdd)` | log a food to a meal, change a logged food (reads the day's log and keeps what the edit leaves out), delete logged foods (reads the day's log and refuses an id that is not on it; a real `DELETE` with a JSON body), and log calories and macros without a food. The region and language (`Locale`) and the time of day are always passed in, where python-garminconnect fills them from the nutrition settings and the profile |
| `create_custom_food(&NewCustomFood, Locale)` / `update_custom_food(&food)` / `delete_custom_food(id)` / `create_custom_meal(name, &[MealFood], Locale)` / `update_custom_meal(&meal)` / `delete_custom_meal(id)` | custom foods and meals. An update takes the full object (it must carry its id, or Garmin would create a new one). Garmin answers 403 to the probe account for `customFood`, `customMeal` and food search, so those requests could not be confirmed; the day's food log that the logged-food edit and delete read first (`get_food_logs`) was |
| `update_device_settings(id, &settings)` / `set_primary_training_device(id)` / `set_primary_activity_tracker(id)` / `send_scheduled_workouts_to_devices()` | write a partial device settings object (read it with `get_device_settings`, send only what changes), choose the primary training device and the primary wearable, and push the scheduled workouts to the devices |
| `set_sleep_note(date, note)` / `delete_sleep_note(date)` | the note on a day's sleep |
| `add_nap(start, end, time_zone)` / `set_nap_window(date, current_start, start, end, time_zone)` / `delete_nap(date, nap_start)` | naps (5 minutes to 3 hours, whole seconds; Garmin takes only a nap that ends today in the profile's zone and refuses overlaps) |
| `set_sleep_window(start, end, time_zone)` / `create_sleep_window(start, end, time_zone)` | change when a night started and ended (it reads the night, replaces its four timestamps and sends the whole record back), or add a night to a day that has none (it reads the day first and refuses to replace a night). The day is the end's day in `time_zone`, which must be the profile's. A night cannot be deleted |

## Roadmap

Planned, in order (the issues and milestones are on GitHub; this is a plan, not a promise):

- **Done, v0.7.0**: daily summaries and statistics (steps, stress and sleep series, weekly and
  monthly stats, weight ranges, body composition, blood pressure, lifetime totals, resting heart
  rate).
- **Done, v0.8.0**: multi-factor (MFA) login (experimental: fake server only), the OAuth1
  `mfa_token` carried into the exchange, a backoff for Garmin's rate limits, and a check of the
  `garmin.cn` URLs.
- **Done, v0.9.0**: gear, devices, personal records, badges and challenges, goals, the calendar,
  training plans and courses, menstrual data and nutrition (36 reads, 23 typed forms). Goals, plans
  and the in-progress and completed challenge lists were empty on the account they were checked
  against, so they have no typed form.
- **Done, v0.10.0**: 60 writes (the calendar, activities, gear, weigh-ins and blood pressure,
  sleep, goals and zones, courses, nutrition and devices) and four reads they need, checked
  against a fake server. Since then 46 of the 60 have run against a real account
  (`docs/real-account.md`); the other 14 are unverified. Garmin answers 403 to the test account
  for every nutrition write.
- **v1.0.0**: an API review (including what to do about the unverified writes), a guide, and a
  semver and MSRV policy.

## Stability

From 1.0.0 the ported methods, the extension reads and the main types follow semver; the
`unverified-writes` feature, the hidden internal modules and the fields of the typed response
structs do not (a field's type may be corrected in a minor release). The minimum Rust version is
1.88 and is raised only in a minor release. The full policy is in
[docs/stability.md](docs/stability.md).

## Rate limits and blocking

An API request that Garmin answers with 429 (or 427) is retried up to three times (change it with
`Builder::rate_limit_retries`, `0` turns it off), waiting 1 s, 2 s, 4 s, ... up to 30 s
(`Builder::rate_limit_backoff`), or what a `Retry-After` header says; a `Retry-After` of more
than a minute is not waited for. When the retries run out the call fails with
`Error::RateLimited { status, retry_after_secs }`. The sign-in, the MFA code check and the token
refresh are never retried: repeating a login is what gets an account locked.

Out of scope: Garmin sits behind Cloudflare and can refuse a client by its TLS fingerprint. This
crate uses `reqwest` with rustls, which looks like no browser, and does nothing to hide that; if
Garmin blocks it, the answer is an HTTP error, not something a retry fixes.

## Differences from the JavaScript library (on purpose)

- No process-wide "refresh in progress" flag: a failed token refresh returns an
  error instead of leaving later requests waiting forever.
- A failed refresh keeps the old token; only one refresh runs per client, and
  requests waiting on it get its new token or its error.
- Every request has a timeout, and each refresh has a deadline.
- Token files are written with mode `0600`.
- A 401 when no token is loaded is an error, not `undefined`.
- `Accept-Encoding` leaves out the obsolete `compress`.
- An upload that gets a 401 is sent again with the same file after the refresh. The
  JavaScript library re-sends an already-read file stream and never gets an answer.
- An MFA page is told apart (`Error::MfaRequired`, or a challenge from `start_login`); the
  original ends it in "Ticket not found or MFA". The `mfa_token` Garmin sends is passed on to the
  token exchange (garth does the same); a token without one exchanges as in the original.
- A 429 or 427 is retried and then `Error::RateLimited` (see "Rate limits and blocking"); the
  original reports the plain HTTP error.
- `update_weight` requires the time zone; the JavaScript library, given none, uses the
  process's zone.

## How it is built

Test-first. Every behaviour is pinned by a test against a fake Garmin server
before the code is written; no test calls the real Garmin.

## License

MIT — see [LICENSE](LICENSE). Includes the original library's copyright notice.
