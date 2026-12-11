# Golden captures

`capture.mjs` runs the JavaScript library `garmin-connect` **1.6.2** (same axios,
form-data, oauth-1.0a, qs and luxon versions vert resolves: see `package.json`
`overrides`) against a local fake server and writes what it sends to
`tests/golden/`. The Rust port is tested against these files.

- **Never contacts Garmin or S3.** An axios adapter rewrites every URL to
  `http://127.0.0.1:<port>/<original-host>/<path>` and hands it to axios's real
  Node http adapter, so headers and body bytes are what the library would send.
  It also works with networking off: `unshare -rn sh -c 'ip link set lo up; node capture.mjs'`.
- **No real credentials.** Username `test-user@example.com`, password `test-pass word&+`;
  all tokens are made up (`OT1`, `AT1`, …).
- **Deterministic.** `Date`, `Date.now`, `Math.random` and `crypto.randomBytes` are
  frozen, so two runs give byte-identical files. Frozen time: 2025-12-10T00:00:00Z, TZ UTC.
- `Host` is recorded as the original host; `Content-Length` is as sent.

Re-run: `npm ci && node capture.mjs` from this folder (Node 22).

**Why these versions are old.** `npm audit` reports advisories for the pinned `axios` and `qs`.
They are pinned on purpose: the captures must show what the original library sends with the
versions an application resolves (the `User-Agent: axios/1.18.1` is part of what the Rust port
copies). This folder is development tooling only: it is not in the published crate, runs only
against a local fake server on `127.0.0.1`, never reads untrusted input and never contacts Garmin.
Moving the pins means re-capturing, and re-checking every golden file that changes.

## Files
- `<scenario>.json`: `requests` (method, url, query, headers in wire order, body as UTF-8 and base64) plus the call's `result` or `error` text.
- `export_token_files/`: the two files `exportTokenToFile` writes after `login_ok`.
- `oauth1_vectors.json`: signing inputs and the exact `authorize()`, header and `qs.stringify` output of `oauth-1.0a` 2.2.6.

## Facts these captures established (2026-12-10)
1. Login sends 6 requests: consumer GET (S3), SSO embed GET, sign-in GET, sign-in POST, preauthorized GET, exchange POST.
2. **No cookies are sent back** between login steps (axios on Node has no cookie jar); the fake server sets one in step 2 and no later request carries a `Cookie` header.
3. **The sign-in POST is `multipart/form-data`** with a form-data boundary, even though the code sets `Content-Type: application/x-www-form-urlencoded`: axios replaces it with form-data's own header.
4. The SSO GETs and the consumer GET send axios's default `User-Agent: axios/1.18.1` and `Accept: application/json, text/plain, */*`; only the sign-in POST uses the browser User-Agent.
5. The exchange POST carries the OAuth params in the query string, `Content-Length: 0`.
6. `var status = "LOCKED"` (with spaces) does **not** trigger the locked-account error; `var status="LOCKED"` does.
7. After one failed refresh, the next 401 waits forever (`get_401_refresh_fails`: second call gave no answer within 1.5 s). This is the bug the Rust port does not copy.
8. `expires_at` = now + `expires_in` in seconds; it is fractional when the clock is not on a whole second.

### Request options (full-port step 01, 2026-12-10)
9. `params`: `null` and `undefined` are left out; `""` is kept as `empty=`; `true` → `true`. Keys and values go through axios's `encodeURIComponent` with `:`, `$` and `,` put back and a space as `+`. Node's `new URL` then escapes `'` as `%27` (`get_params`).
10. Params are added to an existing query with `&`; a space already in the URL becomes `%20` (`get_params_with_query`). The retry after a refresh sends the same query (`get_params_401_then_refresh`).
11. `responseType: 'arraybuffer'` returns a `Buffer` with the exact bytes, also after a refresh. On an error status the message shows the body as `{"type":"Buffer","data":[…]}` (`get_bytes_500`). Without it, an XML body stays a string (`get_text_xml`), and a leading UTF-8 BOM is dropped (`get_text_bom`): a downloaded TCX/GPX/KML never keeps its BOM.
12. `uploadActivity` sends form-data's multipart body: boundary = 26 dashes + 24 hex digits, part headers `Content-Disposition: form-data; name="userfile"; filename="<base name>"` and `Content-Type: application/octet-stream` for `.fit`, plus a `Content-Length` (`upload_fit`). Field and file names go through form-data's `escapeHeaderParam`: CR, LF and `"` become `%0D`, `%0A`, `%22`; non-ASCII stays raw UTF-8 (`upload_odd_name`). Fixture: `tests/golden/fixtures/upload_tiny.fit` (made-up bytes).
13. **An upload that gets a 401 never finishes**: after the refresh the retry re-sends a file stream that is already read, so the server waits for a body that never comes (`upload_401_then_refresh`: no answer within 1.5 s).

### Activity reads and user settings (full-port step 02, 2026-12-10)
14. `getUserSettings` GETs `userprofile-service/userprofile/user-settings/` — the trailing slash is part of the URL (`get_user_settings`).
15. `getActivities` sends `start`, `limit`, `activityType`, `subActivityType` in that order; arguments left `undefined` are not sent (`get_activities` has only `start` and `limit`; `get_activities_with_types` has all four).
16. `getActivity` throws `Missing activityId` before any request for a falsy id — so `activityId: 0` is also an error (`get_activity_missing`: 0 requests); otherwise it GETs `activity-service/activity/<id>` (`get_activity`).
17. `countActivities` sends `aggregation=lifetime`, `startDate=1970-01-01`, `endDate=<today>` and `metric=duration` (`count_activities`). `endDate` is luxon's local `yyyy-MM-dd`: it follows the process's time zone, so near midnight the day differs per zone (`count_end_date`: UTC 23:00Z → the earlier day, Asia/Makassar 16:00Z → the next day).

### Activity download and delete (full-port step 03, 2026-12-10)
18. `downloadOriginalActivityData` GETs `download-service/export/{tcx,gpx,kml}/activity/<id>` as text and `download-service/files/activity/<id>` as bytes (`responseType: 'arraybuffer'`). The text path drops a leading BOM before writing: the captured tcx answer carries a BOM on the wire and the file the original writes does not keep it (`download_tcx`).
19. The file is written as `<dir>/<id>.<type>`; the goldens record it as `written_base64`, the byte-identical target for the port (`download_tcx`, `download_gpx`, `download_kml`, `download_zip`).
20. A missing `dir` is created first, one level only (`download_missing_dir`: `dir_created`).
21. An unknown type throws `downloadOriginalActivityData - Invalid type: <type>` — after the directory is already created (`download_invalid_type`). The Rust port moves this check into `ExportFileType::from_str` (before the call), so that quirk cannot happen there.
22. `deleteActivity` POSTs `activity-service/activity/<id>` with `X-Http-Method-Override: DELETE`, `Content-Type: application/x-www-form-urlencoded` and `Content-Length: 0` (`delete_activity`). Falsy ids throw `Missing activityId` before any request (`delete_activity_missing`, `download_activity_missing`).

### uploadActivity (full-port step 04, 2026-12-10)
23. The upload goes to `upload-service/upload/.<format>` with the format **as given**: `GPX` gives `upload/.GPX` — the lowercased `detectedFormat` is only for the check (`upload_upper_gpx`).
24. The part's `Content-Type` comes from the bundled mime table by file name: `application/gpx+xml` for `.gpx`, but `application/octet-stream` for `.tcx` — the table does not know `tcx` (`upload_tcx`). The port maps `gpx` file names → `application/gpx+xml` and everything else → `application/octet-stream`; a name with some other mime-known extension (say `.xml`) is the one place the port would differ from the original.
25. The format check fails before any request: `format=""` is falsy, so the detected format is the file extension **with its dot** and never matches (`upload_empty_format`: `uploadActivity - Invalid format: `); any other unknown format fails with the text as given (`upload_invalid_format`: `... : zip`).
26. A missing file fails with Node's `ENOENT` text and no request (`upload_missing_file`). The port reads the file before the request instead of streaming it — which is also why its re-sent upload after a 401 works (fact 13).

### Workouts: read and delete (full-port step 06, 2026-12-10)
27. `getWorkouts(start, limit)` sends `workout-service/workouts?start=&limit=`; both are dropped when `undefined` (`get_workouts_no_params`).
28. The workout id is a **string**: `"0"` is truthy and goes through (`get_workout_detail_zero_string`); `""` is rejected before any request. The two methods use different texts: `Missing workoutId` for `getWorkoutDetail`, `Missing workout` for `deleteWorkout`. `WORKOUT(id)` would give the collection URL for a falsy id, but both guards make that unreachable.
29. `deleteWorkout` is the same POST with `X-Http-Method-Override: DELETE` as `deleteActivity` (`delete_workout`).

### Workouts: add (full-port step 07, 2026-12-10)
30. `addRunningWorkout` posts the Running template as JSON in this key order: `description` (when set), `workoutId` (when set), `sportType`, `workoutName`, `workoutSegments`. `description` and `workoutId` are `undefined` in the template, so they are left out until set (`add_running_workout`, `add_workout_running_with_id`). Distance is `Math.round(meters)`, ties toward +Infinity: `-2.5` gives `-2` (`add_running_workout_negative_tie`).
31. A falsy description (`""`, `null`, missing) becomes `Added by garmin-connect for Node.js`: in place when the key exists, at the end when it does not (`add_workout_detail*`). For a Running it is the first key.
32. **An invalid Running (no name, or distance 0) is not rejected.** It falls to the generic path, where `_.omit` copies the instance's own `data` key and its inherited methods; JSON drops the methods, so the body is `{"data": {…template…}, "description": "Added by…"}` (`add_running_workout_zero_distance`). The port copies this.
33. A detail loses `workoutId`, `ownerId`, `updatedDate`, `createdDate` and `author` at the top level only; nested keys stay (`add_workout_detail`). `3.0` is written `3`.
34. `addWorkout(undefined)` and `addWorkout(null)` throw `Missing workout` (`add_workout_missing`, `add_workout_null`). The port's types cannot hold a missing workout, so this cannot happen.

### Dates, steps and heart rate (full-port step 09, 2026-12-10)
35. `toDateString` is the calendar date in the **process** time zone (`dates.json`, 3 zones). `calculateTimeDifference` floors with `Math.floor`, so a negative span floors downward (`-90 s` is `-1 h -2 min`).
36. `getLocalTimestamp(date, tz)` reads the UTC wall clock as a **local** time of the process, writes it as the wall clock of `tz` (seconds only: the milliseconds are lost), reads that as local again, and prints it in UTC. With a process in UTC it is the wall clock of `tz`; in any other zone the answer shifts. Ambiguous local times take the earlier instant, times inside a DST gap are read with the offset from before the change. The port matches all 294 table entries (3 process zones x 14 instants x 7 zones). Node 22 writes midnight as `00:00:00` (not `24:00:00`). An unknown zone throws `RangeError: Invalid time zone specified: <tz>`.
37. `getSteps` asks `.../steps/daily/<d>/<d>` and returns the matching day's `totalSteps`. Its errors are not wrapped. A non-list answer is an engine `TypeError` (`days.find is not a function`); the port gives the same text.
38. `getHeartRate` sends `?date=<d>` and wraps every error as `Error in getHeartRate: <message>`.

### Sleep (full-port step 10, 2026-12-10)
39. `getSleepData` sends `?date=<d>` and returns the answer unless it is JavaScript-falsy (an empty body, `0`, `null`, `""`), which is `Invalid or empty sleep data response.`. Every error is wrapped as `Error in getSleepData: <message>`.
40. `getSleepDuration` needs `dailySleepDTO.sleepStartTimestampGMT` and `sleepEndTimestampGMT` to be present (`undefined` is the only rejected value, so `null` passes and counts as 0) and returns `{hours, minutes}` from `calculateTimeDifference`. Its errors are wrapped a second time: `Error in getSleepDuration: Error in getSleepData: <message>`.

### Weight (full-port step 11, 2026-12-10)
41. `getDailyWeightData` GETs `.../weight/dayview/<d>`; a falsy answer is `Invalid or empty weight data response.`; every error is wrapped as `Error in getDailyWeightData: <message>`. `getDailyWeightInPounds` adds no wrapper of its own: it returns `totalAverage.weight / 453.592` when that is a JavaScript number (`0` counts), else `Can't find valid daily weight for this date.` (a string weight is not a number).
42. `updateWeight` POSTs `{dateTimestamp, gmtTimestamp, unitKey: "lbs", value}` to `.../user-weight`, in that key order. `gmtTimestamp` is the ISO string cut to 23 characters (milliseconds kept); `dateTimestamp` is `getLocalTimestamp` (seconds only). `value` goes through `JSON.stringify` (`176` not `176.0`, `NaN` becomes `null`). An unknown zone throws before any request: `Error in updateWeight: Invalid time zone specified: <tz>`. Intended difference: the port requires the zone (the original, given none, uses the process zone).

### Hydration (full-port step 12, 2026-12-10)
43. `getDailyHydration` GETs `.../hydration/allData/<d>` and returns `valueInML * 0.033814`. A falsy answer or a falsy `valueInML` (0 and a missing value included) is `Invalid or empty hydration data response.`; every error is wrapped as `Error in getDailyHydration: <message>`. The multiplication coerces like JavaScript: `"250"` and `"1e3"` are numbers, `true` is 1, text is `NaN` (a capture's `null`). The port reads decimal and exponent strings only (not hex).
44. `updateHydrationLogOunces` reads the profile first (`GET socialProfile`), then PUTs `{calendarDate, valueInML: oz * 29.5735, userProfileId, timestampLocal}` (that key order; `timestampLocal` is the ISO string cut to 23 characters). A profile without `profileId` drops the key, a `null` one keeps it. Every error, a failed profile read included (no PUT is sent then), is wrapped as `Error in updateHydrationLogOunces: <message>`. `NaN` ounces become `valueInML: null`.

### Typed responses (full-port step 14, 2026-12-10), checked against a real account
46. The original's declarations are wrong in two places, found by loading real responses as the declared structs (`examples/typed.rs`): `countActivities` answers a list although `ICountActivities` is an object (no typed form), and `getHeartRate`'s `heartRateValues` are `[timestamp, bpm]` pairs although `HeartRateEntry` is an object (the field is a plain `Value`). Real responses also carry many keys the declarations lack (about 30 per activity); they are kept in `extra`. No captures: the types have no runtime behaviour to record.

### Golf (full-port step 13, 2026-12-10)
45. `getGolfSummary` GETs `.../scorecard/summary`; `getGolfScorecard(id)` GETs `.../scorecard/detail?scorecard-ids=<id>`. Each treats a falsy answer as `Invalid or empty golf summary data response.` / `Invalid or empty golf scorecard data response.` and wraps every error as `Error in getGolfSummary: …` / `Error in getGolfScorecard: …`.
