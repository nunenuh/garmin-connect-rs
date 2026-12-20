# Garmin Connect endpoints checked against a real account

`examples/probe.rs` calls candidate GET paths (leads from python-garminconnect, tag 0.3.22) and
prints the status and the key names only. Run on 2026-12-10, one account, reads only. "200" means
Garmin answered; the shape column is what the answer looked like (no values were recorded).
Paths are relative to `https://connectapi.garmin.com`.

| Path | Result | Shape |
|---|---|---|
| `/hrv-service/hrv/{date}` | 200 | object (`hrvSummary`, `hrvReadings`, sleep times) |
| `/wellness-service/wellness/dailyStress/{date}` | 200 | object (`avgStressLevel`, Body Battery arrays) |
| `/wellness-service/wellness/bodyBattery/reports/daily?startDate=&endDate=` | 200 | list |
| `/wellness-service/wellness/bodyBattery/events/{date}` | 200 | list of events |
| `/wellness-service/wellness/daily/respiration/{date}` | 200 | object |
| `/wellness-service/wellness/daily/spo2/{date}` | 200 | object |
| `/healthstatus-service/healthstatus/summary/{date}` | 200 | object (`metrics`) |
| `/metrics-service/metrics/trainingreadiness/{date}` | 200 | list |
| `/metrics-service/metrics/trainingstatus/aggregated/{date}` | 200 | object |
| `/metrics-service/metrics/trainingstatus/daily/{date}` | 200 | object |
| `/metrics-service/metrics/trainingloadbalance/latest/{date}` | 200 | object |
| `/metrics-service/metrics/maxmet/daily/{date}/{date}` | 200 | empty list on a day without a VO2 max update |
| `/metrics-service/metrics/maxmet/latest/{date}` | 200 | object (`generic`, `cycling`) |
| `/metrics-service/metrics/racepredictions/latest/{displayName}` | 200 | object (`time5K`, `time10K`, ...) |
| `/metrics-service/metrics/endurancescore?startDate=&endDate=` | 200 | object |
| `/metrics-service/metrics/hillscore?startDate=&endDate=` | 200 | object |
| `/fitnessage-service/fitnessage/v2/{date}` | 200 | object |
| `/biometric-service/heartRateZones` | 200 | list per sport |
| `/biometric-service/powerZones/sports/all` | 200 | list |
| `/biometric-service/biometric/latestFunctionalThresholdPower/CYCLING` | 200 | object |
| `/biometric-service/biometric/latestLactateThreshold` | 200 | list |
| `/biometric-service/criticalSwimSpeed/latest/{date}` | 200 | empty answer (no swim data) |
| `/activitylist-service/activities/search/activities?start=&limit=` | 200 | list |
| `/activity-service/activity/{id}/details?maxChartSize=&maxPolylineSize=` | 200 | object |
| `/activity-service/activity/{id}/splits` · `/typedsplits` · `/split_summaries` | 200 | object |
| `/activity-service/activity/{id}/weather` | 200 | object |
| `/activity-service/activity/{id}/hrTimeInZones` · `/powerTimeInZones` | 200 | list of zones |
| `/activity-service/activity/{id}/exerciseSets` | 200 | object |
| `/gear-service/gear/filterGear?activityId=` · `?userProfilePk=` | 200 | list |
| `/activity-service/activity/activityTypes` | 200 | list (156) |
| `/usersummary-service/usersummary/daily/{displayName}?calendarDate=` | 200 | object |
| `/usersummary-service/stats/{steps,stress,hydration}/daily/{start}/{end}` | 200 | list (empty if nothing logged) |
| `/weight-service/weight/dateRange?startDate=&endDate=` | 200 | object |
| `/weight-service/weight/latest?date=` | 200 | object |
| `/userstats-service/wellness/daily/{displayName}?fromDate=&untilDate=` | 200 | object |
| `/device-service/deviceregistration/devices` | 200 | list |
| `/personalrecord-service/personalrecord/prs/{displayName}` | 200 | list |
| `/badge-service/badge/earned` | 200 | list |
| `/calendar-service/year/{year}` | 200 | object |
| `/usersummary-service/usersummary/connectLifetimeTotals` | **404** | wrong path: find the right one |
| `/goal-service/goal/goals` | **400** | needs query parameters: find them |

## Activity paths (v0.6.0 probes, same account, reads only)

| Path | Result | Notes |
|---|---|---|
| `/activitylist-service/activities/search/activities?start=&limit=` | 200 | filters that really filter: `activityType`, `startDate` (with or without `endDate`), `endDate` (only together with `startDate`: alone it fails to decode), `sortOrder=asc`, `search=` (name). `minDistance` and `excludeChildren` change nothing |
| `/activity-service/activity/{id}/prev` · `/next` | 200 | `{"activityId": id-or-null}`; `prev` is the older activity, `next` the newer, `null` at the end of the list |
| `/activity-service/activity/{id}/laps` | 200 | `activityId`, `eventDTOs`, `lapDTOs` |
| `/activity-service/activity/eventTypes` | 200 | list of 9 |
| `/personalrecord-service/personalrecord/prs/{displayName}?activityId=` | 200 | the `activityId` query changes nothing: the same list of records, each with its `activityId` |
| `.../{id}/adjacent`, `/adjacentActivities`, `/previous`, `/relatedActivities`, `/nextPrev` | 404 | no such path; `prev` and `next` are the ones |
| `.../{id}/polyline`, `/polyline/full`, `/map`, `/mapDetails` | 404 | no separate path: the polyline is `geoPolylineDTO` in `/details` |
| `.../{id}/segments`, `/segmentEfforts`, `/records`, `/personalRecords`, `/workoutSteps`, `/relatedAnalysis` | 404 | not found |
| `/segment-service/segment/activity/{id}` | 500 | not usable |

## Wellness and stats paths (v0.7.0 probes, same account, reads only)

| Path | Result | Notes |
|---|---|---|
| `/usersummary-service/usersummary/daily/{displayName}?calendarDate=` | 200 | object (the day's totals) |
| `/wellness-service/wellness/floorsChartData/daily/{date}` | 200 | object (`floorValuesArray`, ..) |
| `/wellness-service/wellness/dailySummaryChart/{displayName}?date=` | 200 | list of intervals (`startGMT`, `steps`, `primaryActivityLevel`): the day's movement |
| `/wellness-service/wellness/dailyMovement/{date}` | **403** | refused |
| `/wellness-service/wellness/daily/im/{date}` | 200 | object (intensity minutes through the day) |
| `/wellness-service/wellness/dailyHeartRate?date=` | 200 | object (what `getHeartRate` reads, with no display name, as the original) |
| `/wellness-service/wellness/dailyHeartRate/{displayName}?date=` | 200 | object (what `get_heart_rate_for_user` reads) |
| `/wellness-service/wellness/dailySleepData/{displayName}?date=&nonSleepBufferMinutes=` | 200 | object (what `get_sleep_data_for_user` reads; `get_sleep_data` reads `/sleep-service/sleep/dailySleepData?date=`) |
| `/usersummary-service/stats/{steps,stress,hydration,im,calories,floors,bodybattery,respiration}/daily/{start}/{end}` | 200 | list per day (`values` or named fields) |
| `/usersummary-service/stats/heartrate/daily/{start}/{end}` | **404** | no heart rate series; resting heart rate is `userstats-service/wellness/daily` with `metricId=60` |
| `/usersummary-service/stats/{steps,stress,floors,calories,hydration}/weekly/{end}/{weeks}` | 200 | list per week (hydration answered an empty list) |
| `/usersummary-service/stats/im/weekly/{start}/{end}` | 200 | list per week (`moderateValue`, `vigorousValue`, `weeklyGoal`) |
| `/usersummary-service/stats/steps/monthly/{end}/{months}` | 200 | list per month. `{start}/{end}` and `stress/monthly` answered 404 |
| `/usersummary-service/stats/heartrate/weekly/..` | **404** | not found |
| `/sleep-service/stats/sleep/daily/{start}/{end}` | 200 | object (`individualStats`, `overallStats`) |
| `/sleep-service/sleep/naps/{date}` | 200 | list (empty on a day without naps) |
| `/sleep-service/stats/sleep/score/daily/..`, `/sleep/{start}/{end}` | **404** | no separate sleep scores path |
| `/weight-service/weight/range/{start}/{end}?includeAll=true` | 200 | object (`dailyWeightSummaries`, ..) |
| `/weight-service/weight/dayview/{date}` | 200 | object (`dateWeightList`, ..) |
| `/bloodpressure-service/bloodpressure/range/{start}/{end}?includeAll=true` | 200 | object (`measurementSummaries`, `categoryStats`) |
| `/userstats-service/wellness/daily/{displayName}?fromDate=&untilDate=&metricId=60` | 200 | object (`allMetrics`, `groupedMetrics`): resting heart rate |
| `/userstats-service/statistics/{displayName}` | 200 | object (`userMetrics`, ..) |
| `/usersummary-service/usersummary/{connectLifetimeTotals,lifetimeTotals,lifetime/..,lifetimeStats/..}`, `/usersummary-service/stats/{lifetime,averages}/..`, `/userstats-service/wellness/averages/..` | **404** | not found: the lifetime totals and averages are in `fitnessstats-service` (next row) |
| `/fitnessstats-service/activity?aggregation=&startDate=&endDate=&metric=..&activityType=&groupByActivityType=` | 200 | the lifetime totals and the averages live here (the service `countActivities` reads): `aggregation` is `daily`, `weekly`, `monthly`, `yearly` or `lifetime`; several `metric` parameters are allowed; each entry is `{date, countOfActivities, stats}` and `stats.all.<metric>` is `{count, sum, avg, min, max}` (`stats.<type>.<metric>` with `groupByActivityType=true`). An unknown metric is not an error |
| `/fitnessstats-service/activity/availableMetrics` | 200 | object: activity type to the list of metrics (24 for running) |

The goals path (400) is resolved in the step that adds it.

## Sign-in with MFA (v0.8.0, fake server only)

Source: garth 0.4.46 (`garth/sso.py`, the embed flow, which is this crate's flow); no MFA account
has run it. Garmin shows an MFA page after the sign-in POST (its `<title>` contains `MFA`) and
sends the code by email or SMS on its own, so there is no request to ask for one (the issue's
`/sso/verifyMFA/mfaCode` lead is not in garth and is not used). The check is a POST to
`/sso/verifyMFA/loginEnterMfaCode` with the sign-in's query string, a form of `mfa-code`,
`embed=true`, `_csrf` (from the MFA page) and `fromPage=setupEnterMfaCode`, the cookies of the
earlier answers and the sign-in URL as `Referer`; success is a page with a ticket. The client
keeps no cookie store, so `sso::sign_in` collects each `Set-Cookie` of the first three answers
by hand and the challenge holds them.

## Gear (v0.9.0, confirmed against a real account)

| Path | Result |
|---|---|
| `/gear-service/gear/filterGear?userProfilePk=<profileId>` | 200, list of gear (`uuid`, `gearPk`, make, model, status, dates) |
| `/gear-service/gear/<uuid>` | 200, one piece of gear |
| `/gear-service/gear/stats/<uuid>` | 200, `totalActivities`, `totalDistance`, dates |
| `/gear-service/gear/user/<profileId>/activityTypes` | 200, list of `{activityTypePk, defaultGear, uuid}` |
| `/activitylist-service/activities/<uuid>/gear?start=&limit=` | 200, list of activities (the activity summary shape) |
| `/gear-service/gear/activities/<uuid>/gear`, `/gear-service/gear/activities/<uuid>`, `/gear-service/gear/user/<profileId>/gear/default` | 404 |

## Devices (v0.9.0, confirmed against a real account)

| Path | Result |
|---|---|
| `/device-service/deviceregistration/devices` | 200, list of registered devices (`deviceId`, capabilities) |
| `/device-service/deviceregistration/devices/<deviceId>` | 200, one device |
| `/device-service/deviceservice/device-info/settings/<deviceId>` | 200, settings |
| `/device-service/deviceservice/user-device/<deviceId>` | 200, `lastUploadTimestamp`, `lastDownloadTimestamp`, status |
| `/device-service/deviceservice/mylastused` | 200, the device that last uploaded |
| `/web-gateway/device-info/primary-training-device` | 200, `PrimaryTrainingDevice`, `WearableDevices`, `RegisteredDevices`, ... |
| `/web-gateway/solar/<deviceId>/<start>/<end>` | 200, `DailySleeps`, `deviceSolarInput`, `listOfAllActivities` |
| `/device-service/devicelist/solar/<deviceId>?...`, `/device-service/sensors/<deviceId>`, `/device-service/sensors/devices/<deviceId>`, `/device-service/devicelist/sensors` | 404 (no sensors read) |

## Personal records (v0.9.0, confirmed against a real account)

`/personalrecord-service/personalrecord/prs/<displayName>` answers 200 with the list of records.
`?type=1` is accepted and answers the same list; no path for record types was found.

## Badges and challenges (v0.9.0, confirmed against a real account)

| Path | Result |
|---|---|
| `/badge-service/badge/earned` | 200, list |
| `/badge-service/badge/available?showExclusiveBadge=true` | 200, list |
| `/badgechallenge-service/badgeChallenge/available?start=1&limit=30` | 200, list |
| `/badgechallenge-service/badgeChallenge/non-completed?start=1&limit=30` | 200 (empty list on the probe account) |
| `/badgechallenge-service/badgeChallenge/completed?start=1&limit=30` | 200 (empty list on the probe account) |
| `/badgechallenge-service/virtualChallenge/available?start=1&limit=30` | 200, list |
| `/badgechallenge-service/virtualChallenge/inProgress?start=1&limit=30` | 200 (empty list on the probe account) |
| `/adhocchallenge-service/adHocChallenge/historical` | 200 (empty list on the probe account) |
| `/adhocchallenge-service/adHocChallenge/available` | 400 |

The empty lists could not show their entry shape, so those reads have no typed form.

## Goals (v0.9.0, confirmed against a real account)

`/goal-service/goal/goals?status=active|future|past` (with `start`, `limit`, `sortOrder`) answers 200
(an empty list on the probe account, so the entry shape is unknown). The earlier 400 was the
missing `status`. `/goal-service/goal/effective`, `.../goals/effective`, `.../effectivegoals` and
`/wellness-service/wellness/dailyStepGoal` answer 404; the step goal is the `stepGoal` of
`/usersummary-service/stats/steps/daily/<day>/<day>`.

## Calendar, plans and courses (v0.9.0, confirmed against a real account)

| Path | Result |
|---|---|
| `/calendar-service/year/<year>` | 200, `yearItems`, `yearSummaries` |
| `/calendar-service/year/<year>/month/<m>` | 200, `calendarItems`; **`m` counts from 0** (0 is January, 11 is December with 31 days) |
| `/calendar-service/year/<year>/month/<m>/day/<d>/start/<s>` | 200, the week holding that day (`startDate`, `endDate`, `calendarItems`); `s=1` starts on Monday, `s=0` on Sunday |
| `/trainingplan-service/trainingplan/plans?start=1&limit=N` | 200, `trainingPlanList` (empty on the probe account) and `searchFilter` |
| `/course-service/course` | 200, list of courses (the same as `/course-service/course/owner/<displayName>`) |
| `/course-service/course/<courseId>` | 200, one course |
| `/workout-service/schedule/<id>`, `/trainingplan-service/trainingplan/phased/<id>`, `/trainingplan-service/trainingplan/active`, `/web-gateway/course/favorites`, `/course-service/course/<id>/gpx` | 404 or 400 |

Scheduled workouts appear as calendar items, so there is no separate read.

## Menstrual and pregnancy data (v0.9.0, confirmed against a real account)

| Path | Result |
|---|---|
| `/periodichealth-service/menstrualcycle/dayview/<date>` | 200 (empty body on the probe account) |
| `/periodichealth-service/menstrualcycle/summary/<date>` | 200 (empty body on the probe account) |
| `/periodichealth-service/menstrualcycle/calendar/<start>/<end>` | 200, `cycleSummaries`, `loggedNoteDays`, `loggedOvulationDays`, `loggedSymptomDays` |
| `/periodichealth-service/menstrualcycle/pregnancysnapshot` | 200 (empty body on the probe account) |
| `/periodichealth-service/menstrualcycle/cyclesummary/<start>/<end>` | 404 |

## Nutrition (v0.9.0, confirmed against a real account)

| Path | Result |
|---|---|
| `/nutrition-service/food/logs/<date>` | 200, `dailyViewType`, `dayEndTime`, `dayStartTime`, `loggedFoodsWithServingSizes`, `mealDate`, `mealDetails` |
| `/nutrition-service/settings/<date>` | 200 (empty body on the probe account) |
| `/nutrition-service/meals/<date>` | 200, `dailyViewType`, `meals` |
| `/nutrition-service/food/search` | 403 |
| recent, recents, favorites, logs range, meals range, summary, weekly under `/nutrition-service/` | 404 |

## Writes (v0.10.0, fake server only)

None of these was sent to Garmin. The shapes come from python-garminconnect (the source tree read
for the extension reads). A real `DELETE` is used where it uses one; the original's `delete` (a
POST with `X-Http-Method-Override: DELETE`) is not.

### Calendar

| Method | Verb and path | Body |
|---|---|---|
| `schedule_workout` | POST `/workout-service/schedule/<workoutId>` | `{"date": "<day>"}` |
| `unschedule_workout` | DELETE `/workout-service/schedule/<scheduledWorkoutId>` | none |
| `move_calendar_item` | PUT `/calendar-service/calendarItem/<itemType>/<id>/date/<day>` | the item with `date` set to the day |
| `create_calendar_event` | POST `/calendar-service/event` | the event object |
| `update_calendar_event` | PUT `/calendar-service/event/<id>` | the event object |
| `delete_calendar_event` | DELETE `/calendar-service/event/<id>` | none |
| `create_calendar_note` | POST `/calendar-service/note` | `{"noteName", "content", "date"}` |
| `update_calendar_note` | PUT `/calendar-service/note/<id>` | `{"id", "noteName", "content", "date"}` |
| `delete_calendar_note` | DELETE `/calendar-service/note/<id>` | none |

### Activities

| Method | Verb and path | Body |
|---|---|---|
| `update_activity` | PUT `/activity-service/activity/<id>` | the fields, then `"activityId": "<id>"` |
| `set_activity_name` | PUT the same path | `{"activityId", "activityName"}` |
| `set_activity_description` | PUT the same path | `{"activityId", "description"}` |
| `set_activity_type` | PUT the same path | `{"activityId", "activityTypeDTO": {"typeId", "typeKey", "parentTypeId"}}` |
| `set_activity_favorite` | PUT the same path | `{"activityId", "metadataDTO": {"favorite"}}` |
| `create_manual_activity_from_json` | POST `/activity-service/activity` | the payload |
| `create_manual_activity` | POST the same path | `activityTypeDTO`, a private `accessControlRuleDTO`, `timeZoneUnitDTO`, `activityName`, `metadataDTO.autoCalcCalories`, `summaryDTO` (`startTimeLocal`, `distance` in metres, `duration` in seconds) |
| `upload_activity_image` | POST `/activity-service/activity/<id>/image` | multipart, field `file` (`image/jpeg` or `image/png`) |
| `delete_activity_image` | DELETE `/activity-service/activity/<id>/image/<imageId>` | none |

Not added: the exercise-sets replace (`PUT .../exerciseSets`, which overwrites every set) and the
activity dogs.

### Gear

Two reads were confirmed against a real account to support the edit: `GET /gear-service/gear/v2/list?start&limit`
(200, a list; each entry has the dashed `uuid`) and `GET /gear-service/gear/v2/<dashed uuid>` (200, an object; with
the undashed uuid of the legacy list it is 404). `GET /gear-service/gear/v2/user-gear-types` and
`/gear-service/gear/types` also answer 200 and are not wrapped.

| Method | Verb and path | Body |
|---|---|---|
| `create_gear` | POST `/gear-service/gear/v2` | `uuid` null, `gearType`, `brand`, `model`, `name`, `firstUseDate`, `maxUsageDate` null, `maxUsageDistanceMeters` (0 for none), `maxUsageDurationSeconds`, `usageType`, `notes`, `associatedActivityTypes` |
| `update_gear` | GET, then PUT `/gear-service/gear/v2/<uuid>`, then GET | the whole gear object with the changed fields replaced |
| `set_gear_status` | PUT `/gear-service/gear/v2/<uuid>/status/<ACTIVE or RETIRED>` | none |
| `delete_gear` | DELETE `/gear-service/gear/v2/<uuid>` | none |
| `set_gear_default` | PUT `/gear-service/gear/<uuid>/activityType/<TYPE>/default/true`, or DELETE `/gear-service/gear/<uuid>/activityType/<TYPE>` | none |
| `add_gear_to_activity` | PUT `/gear-service/gear/link/<uuid>/activity/<activityId>` | none |
| `remove_gear_from_activity` | PUT `/gear-service/gear/unlink/<uuid>/activity/<activityId>` | none |

python-garminconnect says only `SHOES` with `DISTANCE` tracking was confirmed against a real account
for `create_gear`; other gear and usage types are sent upper-cased as given.

### Weigh-ins and blood pressure

| Method | Verb and path | Body |
|---|---|---|
| `add_weigh_in` | POST `/weight-service/user-weight` | `date` (local day), `dateTimestamp` (local), `gmtTimestamp`, `unitKey` (`kg` or `lbs`), `sourceType` `MANUAL`, `value` |
| `delete_weigh_in` | DELETE `/weight-service/weight/<day>/byversion/<samplePk>` | none |
| `set_blood_pressure` | POST `/bloodpressure-service/bloodpressure` | `measurementTimestampLocal`, `measurementTimestampGMT`, `systolic`, `diastolic`, `sourceType` `MANUAL`, `notes`, `pulse` when given |
| `update_blood_pressure` | PUT `/bloodpressure-service/bloodpressure` | the reading with the new `notes` (python-garminconnect: only the note is stored) |
| `delete_blood_pressure` | DELETE `/bloodpressure-service/bloodpressure/<day>/<version>` | none |

Timestamps are `YYYY-MM-DDTHH:MM:SS.mmm` wall clocks. Not added: body composition (python-garminconnect
uploads a FIT file with a weight-scale record; this crate has no FIT writer), a weigh-in with
explicit timestamps, and deleting every weigh-in of a day.

### Sleep

`GET /sleep-service/sleep/dailySleep?date=<day>` (200, an object with an `id`) and
`GET /sleep-service/sleep/naps/<day>?includeOverlaps=true` (200, a list) were confirmed against a real account;
the edits read them first.

| Method | Verb and path | Body |
|---|---|---|
| `set_sleep_note` | PUT `/sleep-service/sleep/dailySleep/<day>/note` | `{"userNote"}` |
| `delete_sleep_note` | DELETE the same path | none |
| `add_nap` | POST `/sleep-service/sleep/nap` | `calendarDate`, `userProfilePK`, `napTimeSec`, `napStartTimestampGMT`, `napEndTimestampGMT` (`YYYY-MM-DDTHH:MM:SS.0`), `napStartTimeOffset`, `napEndTimeOffset` (minutes from GMT), `napSource` 2 |
| `set_nap_window` | GET naps, then PUT `/sleep-service/sleep/nap/<day>/<oldStartMs>/<oldEndMs>` | the `add_nap` body, plus the nap's `deviceId` when it has one |
| `delete_nap` | DELETE `/sleep-service/sleep/nap/<day>/<startMs>` | none |
| `set_sleep_window` | GET dailySleep, PUT `/sleep-service/sleep/dailySleep/<id>`, GET again | the whole record with `sleepStartTimestampGMT`, `sleepEndTimestampGMT`, `sleepStartTimestampLocal`, `sleepEndTimestampLocal` replaced (local is the zone's wall clock encoded as epoch milliseconds) |
| `create_sleep_window` | GET dailySleep, POST `/sleep-service/sleep/dailySleep`, GET again | `calendarDate`, the two GMT timestamps, `sleepTimeSeconds`, `napTimeSeconds` 0, `sleepWindowConfirmed` true, `userProfilePK`, `sleepWindowConfirmationType` `manually_confirmed` |

python-garminconnect says a night cannot be deleted (405). It takes the profile's zone from the profile; here the zone
is an argument.

### Goals and zones

`GET /wellness-service/wellness/wellness-goals/consolidated/steps/<day>` (200, an object with `userGoal`, `userGoalCategory`,
`deviceGoal`, `effective`, `goalType`, `syncedToDevice`) and `GET /biometric-service/heartRateZones/v2` (200, a list) were
confirmed against a real account. `GET /biometric-service/powerZones/all` answers 405: it is write-only.

| Method | Verb and path | Body |
|---|---|---|
| `set_daily_goal` | PUT `/goal-service/goal/user/effective/<goal-type>/<day>` (lower-case dashed; `WEIGHT_GRAMS` as is) | `{"goalValue", "goalType"}` |
| `set_steps_goal` | GET, then PUT `/wellness-service/wellness/wellness-goals/consolidated/steps/<day>` | the goal object with `userGoal` and `userGoalCategory` (`manual`, or `my-auto` with `userGoal` 0) |
| `update_heart_rate_zones` | PUT `/biometric-service/heartRateZones/` | a list of per-sport zone objects |
| `update_power_zones` | PUT `/biometric-service/powerZones/all` | a list of per-sport zone objects |

Goals themselves (`get_goals`) were empty on the probe account, so there is no create or edit for them: python-garminconnect
has none either.

### Courses

`GET /course-service/course/convert/activity/<activityId>` (200, an unsaved course object with `courseName`, `courseLines`,
`coursePoints`, `boundingBox`, `distanceMeter`, ...) and `GET /course-service/course/favorites` (200, a list) were confirmed
against a real account.

| Method | Verb and path | Body |
|---|---|---|
| `create_course` | POST `/course-service/course` | the full course object |
| `update_course` | PUT `/course-service/course/<id>` | the full course object |
| `delete_course` | DELETE `/course-service/course/<id>` | none |
| `set_course_favorite` (true) | POST `/course-service/course/favorites` | `{"courseId"}` |
| `set_course_favorite` (false) | DELETE `/course-service/course/favorites/course/<id>` | none |
| `import_course` | POST `/course-service/course/import` | multipart field `file` (`.gpx`, `.tcx`, `.fit`) |

### Nutrition

The nutrition service answers 403 on the probe account for `customFood`, `customMeal` and `food/search` (read-only probe), so
the custom food and meal requests, and the reads they depend on, could not be confirmed. The day's food log
(`GET /nutrition-service/food/logs/<day>`, which `update_food_log` and `delete_food_logs` read first) answered 200. Shapes are from python-garminconnect
`nutrition.py` (`logSource` is `GCW`, a timestamp is UTC with milliseconds and `Z`).

| Method | Verb and path | Body |
|---|---|---|
| `log_food` | PUT `/nutrition-service/food/logs` | `{"mealDate", "foodLogItems": [{"logId": null, "logTimestamp", "logSource", "logCategory": "REGULAR_LOG", "mealTime", "action": "ADD", "mealId", "foodId", "servingId", "source", "regionCode", "languageCode", "servingQty", "customMealId": null}]}` |
| `update_food_log` | GET `/nutrition-service/food/logs/<day>`, then PUT the same path as `log_food` | one item with `"action": "UPDATE"`, built from the logged item |
| `delete_food_logs` | GET `/nutrition-service/food/logs/<day>`, then DELETE `/nutrition-service/food/logs/<day>` | `{"logIds": [...]}` |
| `quick_add_food` | PUT `/nutrition-service/food/logs/quickAdd` | `{"mealDate", "quickAddItems": [{"name", "logId", "logTimestamp", "logSource", "logCategory": "QUICK_ADD", "mealTime", "mealId", "action", "calories", "carbs", "protein", "fat"}]}` |
| `create_custom_food`, `update_custom_food` | PUT `/nutrition-service/customFood` | `{"foodMetaData": {...}, "nutritionContents": [...]}` (an update has the food's id in `foodMetaData.foodId`) |
| `delete_custom_food` | DELETE `/nutrition-service/customFood/<id>` | none |
| `create_custom_meal`, `update_custom_meal` | PUT `/nutrition-service/customMeal` | `{"customMeal": {...}}` |
| `delete_custom_meal` | DELETE `/nutrition-service/customMeal/<id>` | none |

Not added: `log_custom_meal`, `copy_food_logs`, `move_food_logs`, `recognize_food_image`, `update_nutrition_meals`,
`update_nutrition_settings`, favourites, nutrition images, recipes (they need reads that cannot be confirmed here). Also left out:
python-garminconnect's refusal of a second edit for five minutes after one that got no answer, and its check that a create's answer
holds the new id.

### Devices

python-garminconnect marks the settings write as "not verified against a live device"; the two primary-device calls it marks as
verified live. Neither was run here. The reads they pair with (`get_device_settings`, `get_primary_training_device`) were
confirmed against a real account.

| Method | Verb and path | Body |
|---|---|---|
| `update_device_settings` | PUT `/device-service/deviceservice/device-info/settings/<id>` | a partial settings object |
| `set_primary_training_device` | PUT `/userprofile-service/userprofile/user-settings/primary-training-device` | `{"deviceId"}` |
| `set_primary_activity_tracker` | PUT `/device-service/deviceservice/device-info/<id>/primary-activity-tracker` | none (Garmin answers 204) |
| `send_scheduled_workouts_to_devices` | PUT `/workout-service/schedule/sendtodevices` | none |
