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

The unconfirmed paths (lifetime totals, goals) are resolved in the step that adds them.
