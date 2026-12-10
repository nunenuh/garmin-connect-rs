# Changelog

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
