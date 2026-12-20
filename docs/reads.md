# Reads

118 read methods (the original's reads and the extensions). Every method returns a `serde_json::Value`, wraps an error as `Error in <method>: <message>`, and (where the column says so) has a `*_typed` form that returns a struct. Generated from the doc comments by `tools/gen_method_docs.py`. The paths are in [endpoints.md](endpoints.md).

## The original's own members

| Method | What it does | Typed |
|---|---|---|
| `get_user_profile` | `getUserProfile()`: GET `userprofile-service/socialProfile` | yes |
| `get_user_settings` | `getUserSettings()`: GET `userprofile-service/userprofile/user-settings/` (the original keeps the trailing slash) | yes |
| `get_user_settings_no_slash` | `getUserSettings()` at the address without the trailing slash: GET `userprofile-service/userprofile/user-settings` |  |
| `get_activities` | `getActivities(start, limit, activityType, subActivityType)`: GET the activities search with those params; values left `None` are not sent, the way axios drops `undefined` | yes |
| `get_activity` | `getActivity({ activityId })`: GET one activity | yes |
| `count_activities` | `countActivities()`: GET the lifetime totals |  |
| `get_with_query` | `get(url, { params })`: an authenticated GET with query parameters |  |
| `get_bytes` | `get(url, { responseType: 'arraybuffer' })`: an authenticated GET returning bytes |  |
| `get_workouts` | `getWorkouts(start, limit)`: GET the workout list | yes |
| `get_workout_detail` | `getWorkoutDetail({ workoutId })`: GET one workout | yes |
| `get_steps` | `getSteps(date)`: the day's `totalSteps` (as the answer has it; `null` if absent) |  |
| `get_heart_rate` | `getHeartRate(date)`: GET the day's heart rate | yes |
| `get_sleep_data` | `getSleepData(date)`: GET the day's sleep | yes |
| `get_sleep_duration` | `getSleepDuration(date)`: `{hours, minutes}` between the sleep start and end |  |
| `get_daily_weight_data` | `getDailyWeightData(date)`: GET the day view | yes |
| `get_daily_weight_in_pounds` | `getDailyWeightInPounds(date)`: `totalAverage.weight` (grams) in pounds, which is `grams / 453.592` |  |
| `get_daily_hydration` | `getDailyHydration(date)`: the day's `valueInML` in ounces (`ml * 0.033814`) |  |
| `get_golf_summary` | `getGolfSummary()`: the golf scorecard summaries | yes |
| `get_golf_scorecard` | `getGolfScorecard(id)`: GET the scorecard with `?scorecard-ids=<id>` | yes |
| `download_original_activity_data` | `downloadOriginalActivityData({ activityId }, dir, type)`: fetch the activity's original file and write `<dir>/<id>.<type>` |  |

## Account, gear, goals, badges, calendar, courses and plans

| Method | What it does | Typed |
|---|---|---|
| `get_gear_list` | `getGearList()`: all gear (shoes, bikes and more) with its make, model, status and dates | yes |
| `get_gear_defaults` | `getGearDefaults()`: which gear is the default for each activity type | yes |
| `get_gear_details` | `getGearDetails(uuid)`: one piece of gear | yes |
| `get_gear_stats` | `getGearStats(uuid)`: the activities and distance logged with a piece of gear | yes |
| `get_gear_activities` | `getGearActivities(uuid, start, limit)`: one page of the activities that used a piece of gear | yes |
| `get_devices` | `getDevices()`: the devices registered to the account, with their capabilities | yes |
| `get_device` | `getDevice(id)`: one registered device | yes |
| `get_device_settings` | `getDeviceSettings(id)`: a device's settings (alarms, units, activity tracking and more) | yes |
| `get_device_sync_status` | `getDeviceSyncStatus(id)`: when a device last uploaded and downloaded | yes |
| `get_last_used_device` | `getLastUsedDevice()`: the device that last uploaded | yes |
| `get_primary_training_device` | `getPrimaryTrainingDevice()`: the primary training device, and the wearable, registered and training-status-only devices |  |
| `get_device_solar` | `getDeviceSolar(id, start, end)`: a solar device's days from `start` to `end` (no end means today): `DailySleeps`, `deviceSolarInput`, `listOfAllActivities` |  |
| `get_personal_records` | `getPersonalRecords()`: the account's personal records (fastest 1 km, longest run and so on), each with the activity that set it (reads the profile once for its display name) | yes |
| `get_earned_badges` | `getEarnedBadges()`: the badges earned, with their category, points and dates | yes |
| `get_available_badges` | `getAvailableBadges(include_exclusive)`: every badge there is, earned or not; `include_exclusive` adds the exclusive ones | yes |
| `get_available_badge_challenges` | `getAvailableBadgeChallenges(start, limit)`: the badge challenges you can join | yes |
| `get_in_progress_badge_challenges` | `getInProgressBadgeChallenges(start, limit)`: the badge challenges you joined and have not finished |  |
| `get_completed_badge_challenges` | `getCompletedBadgeChallenges(start, limit)`: the badge challenges you finished |  |
| `get_available_virtual_challenges` | `getAvailableVirtualChallenges(start, limit)`: the virtual challenges you can join | yes |
| `get_in_progress_virtual_challenges` | `getInProgressVirtualChallenges(start, limit)`: the virtual challenges you are in |  |
| `get_ad_hoc_challenge_history` | `getAdHocChallengeHistory()`: the ad hoc challenges you took part in |  |
| `get_goals` | `getGoals(status, start, limit)`: your goals, one page, oldest first |  |
| `get_steps_goal` | `getStepsGoal(date)`: the daily step goal in force on `date` (no date means today), or `null` when Garmin has no entry for that day |  |
| `get_calendar_year` | `getCalendarYear(year)`: the year's calendar summary (`yearItems`, `yearSummaries`) | yes |
| `get_calendar_month` | `getCalendarMonth(year, month)`: a month's calendar items (activities, scheduled workouts, weigh-ins, naps; see each item's `itemType`) | yes |
| `get_calendar_week` | `getCalendarWeek(year, month, day, monday_start)`: the calendar items of the week that holds that day, the week starting on Monday or on Sunday | yes |
| `get_training_plans` | `getTrainingPlans(start, limit)`: your training plans (`trainingPlanList`) and the filter the list was made with | yes |
| `get_courses` | `getCourses()`: your courses (`courseId`, name, distance, elevation, activity type) | yes |
| `get_course` | `getCourse(id)`: one course, with its description and route points |  |
| `get_menstrual_day` | `getMenstrualDay(date)`: the day's menstrual cycle log (no date means today) |  |
| `get_menstrual_summary` | `getMenstrualSummary(date)`: the cycle summary around a day (no date means today) |  |
| `get_menstrual_calendar` | `getMenstrualCalendar(start, end)`: the cycles in a span (no end means today): `cycleSummaries` and the days with notes, ovulation or symptoms logged | yes |
| `get_pregnancy_snapshot` | `getPregnancySnapshot()`: the pregnancy summary |  |
| `get_food_logs` | `getFoodLogs(date)`: the foods logged on a day (no date means today), with serving sizes and the day's `mealDetails` | yes |
| `get_nutrition_settings` | `getNutritionSettings(date)`: the nutrition settings in force on a day (no date means today) |  |
| `get_meals` | `getMeals(date)`: the meals of a day (no date means today) | yes |
| `get_gear_list_v2` | `getGearListV2(start, limit)`: the gear list the web app uses |  |
| `get_gear_details_v2` | `getGearDetailsV2(uuid)`: one piece of gear, by the dashed uuid of `get_gear_list_v2` |  |
| `get_course_favorites` | `getCourseFavorites()`: the courses marked as favourite |  |
| `convert_activity_to_course` | `convertActivityToCourse(activityId)`: an activity's track as a course object that is not saved yet; pass it to `create_course` to save it |  |

## Activities

| Method | What it does | Typed |
|---|---|---|
| `search_activities` | `searchActivities(start, limit, filters)`: one page of the activity list, narrowed by `filters` | yes |
| `get_adjacent_activities` | `getAdjacentActivities(activityId)`: the activity before (`previous`, older) and the one after (`next`, newer) this one, each as Garmin answers it (`{"activityId": ..}`, with a `null` id at the end of the list) | yes |
| `get_activity_details` | `getActivityDetails(activityId, maxChartSize, maxPolylineSize)`: the activity's metric series (`activityDetailMetrics`, described by `metricDescriptors`), its GPS polyline and heart rate | yes |
| `get_activity_polyline` | `getActivityPolyline(activityId, maxPoints)`: the GPS track (`geoPolylineDTO`: start and end point, bounds and the points), or `null` for an activity without GPS. Garmin has no path for it, so this reads the details with a one-row chart and takes the polyline | yes |
| `get_activity_splits` | `getActivitySplits(activityId)`: the activity's splits (`lapDTOs`, `eventDTOs`) | yes |
| `get_activity_typed_splits` | `getActivityTypedSplits(activityId)`: the splits with their kind (interval, run, rest..) | yes |
| `get_activity_laps` | `getActivityLaps(activityId)`: the laps (`lapDTOs`, `eventDTOs`) | yes |
| `get_activity_split_summaries` | `getActivitySplitSummaries(activityId)`: the splits summed by kind | yes |
| `get_activity_hr_in_zones` | `getActivityHrInZones(activityId)`: seconds spent in each heart rate zone | yes |
| `get_activity_power_in_zones` | `getActivityPowerInZones(activityId)`: seconds spent in each power zone | yes |
| `get_activity_weather` | `getActivityWeather(activityId)`: the weather at the start of the activity | yes |
| `get_activity_gear` | `getActivityGear(activityId)`: the gear (shoes, a bike) used on the activity | yes |
| `get_activity_exercise_sets` | `getActivityExerciseSets(activityId)`: the sets of a strength activity | yes |
| `get_personal_records_for_activity` | `getPersonalRecordsForActivity(activityId)`: the personal records set in this activity | yes |
| `get_activity_types` | `getActivityTypes()`: every activity type Garmin knows (`typeKey`, `typeId`, parent) | yes |
| `get_activity_event_types` | `getActivityEventTypes()`: the event types an activity can carry (race, training..) | yes |

## Daily and weekly wellness

| Method | What it does | Typed |
|---|---|---|
| `get_user_summary` | `getUserSummary(date)`: the day's totals (steps, distance, calories, floors, stress, Body Battery, intensity minutes, sleep and more) | yes |
| `get_sleep_data_for_user` | `getSleepDataForUser(date, nonSleepBufferMinutes)`: the day's sleep from the wellness service, keyed by the display name: GET `/wellness-service/wellness/dailySleepData/{displayName}?date=&nonSleepBufferMinutes=` |  |
| `get_heart_rate_for_user` | `getHeartRateForUser(date)`: the day's heart rate keyed by the display name: GET `/wellness-service/wellness/dailyHeartRate/{displayName}?date=` |  |
| `get_floors` | `getFloors(date)`: floors climbed and descended through the day | yes |
| `get_daily_movement` | `getDailyMovement(date)`: steps and activity level for each interval of the day (a list of `startGMT`, `endGMT`, `steps`, `primaryActivityLevel`) | yes |
| `get_daily_stats` | `getDailyStats(stat, start, end)`: one entry per day from `start` to `end` (no end means today) for the chosen series | yes |
| `get_weekly_stats` | `getWeeklyStats(stat, end, weeks)`: one entry per week for the `weeks` weeks up to `end` (no end means today) | yes |
| `get_weekly_intensity_minutes` | `getWeeklyIntensityMinutes(start, end)`: moderate and vigorous intensity minutes per week from `start` to `end` (no end means today), with the weekly goal | yes |
| `get_monthly_steps` | `getMonthlySteps(end, months)`: steps per month for the `months` months up to `end` (no end means today) | yes |
| `get_sleep_stats` | `getSleepStats(start, end)`: sleep per night from `start` to `end` (no end means today) and the averages over them (`individualStats`, `overallStats`) | yes |
| `get_sleep_scores` | `getSleepScores(start, end)`: the sleep score of each night from `start` to `end`, as a list of `{calendarDate, sleepScore, sleepScoreQuality}` (`null` for a night without one) | yes |
| `get_naps` | `getNaps(date)`: the naps of the day (an empty list when there were none) |  |
| `get_weigh_ins` | `getWeighIns(start, end)`: the weigh-ins from `start` to `end` (no end means today) and their average (`dateWeightList`, `totalAverage`) | yes |
| `get_body_composition` | `getBodyComposition(start, end)`: the daily weight summaries from `start` to `end` with every measurement the scale took (body fat, water, bone and muscle mass, ..), `null` where it took none | yes |
| `get_latest_weight` | `getLatestWeight(date)`: the latest weight on or before the day (no date means today) | yes |
| `get_blood_pressure` | `getBloodPressure(start, end)`: the blood pressure measurements from `start` to `end` (no end means today), with the category statistics | yes |
| `get_activity_stats` | `getActivityStats(aggregation, start, end, metrics, activityType, groupByActivityType)`: the activities summed up per period | yes |
| `get_lifetime_totals` | `getLifetimeTotals(metrics, groupByActivityType)`: the totals and averages of every activity ever recorded, up to today (one entry; see `get_activity_stats`(Self::get_activity_stats) for its shape) | yes |
| `get_activity_stats_metrics` | `getActivityStatsMetrics()`: the metrics each activity type can be summed by |  |
| `get_rhr_daily` | `getRhrDaily(start, end)`: the resting heart rate of each day from `start` to `end` (no end means today) | yes |

## Health and training metrics

| Method | What it does | Typed |
|---|---|---|
| `get_hrv_data` | `getHrvData(date)`: the night's heart-rate variability | yes |
| `get_stress_data` | `getStressData(date)`: the day's stress levels (with the Body Battery series) | yes |
| `get_body_battery` | `getBodyBattery(start, end)`: the Body Battery reports from `start` to `end` (no end means today) | yes |
| `get_body_battery_events` | `getBodyBatteryEvents(date)`: what moved the Body Battery that day | yes |
| `get_respiration_data` | `getRespirationData(date)`: the day's breathing rate | yes |
| `get_spo2_data` | `getSpo2Data(date)`: the day's blood-oxygen readings | yes |
| `get_health_status` | `getHealthStatus(date)`: the Health Status summary of the day | yes |
| `get_training_readiness` | `getTrainingReadiness(date)`: the Training Readiness entries of the day | yes |
| `get_training_status` | `getTrainingStatus(date)`: the aggregated Training Status (status, load balance, VO2 max) | yes |
| `get_daily_training_status` | `getDailyTrainingStatus(date)`: the Training Status per device for the day | yes |
| `get_training_load_balance` | `getTrainingLoadBalance(date)`: the latest four-week training load balance | yes |
| `get_max_metrics` | `getMaxMetrics(start, end)`: the VO2 max entries from `start` to `end` (no end means today) |  |
| `get_max_metrics_latest` | `getMaxMetricsLatest(date)`: the latest VO2 max and heat/altitude acclimation | yes |
| `get_race_predictions` | `getRacePredictions()`: the latest 5K, 10K, half marathon and marathon predictions | yes |
| `get_endurance_score` | `getEnduranceScore(start, end)`: the Endurance Score over a span | yes |
| `get_hill_score` | `getHillScore(start, end)`: the Hill Score over a span | yes |
| `get_fitness_age` | `getFitnessAge(date)`: the fitness age and what drives it | yes |
| `get_heart_rate_zones` | `getHeartRateZones()`: the heart-rate zones per sport | yes |
| `get_power_zones` | `getPowerZones()`: the power zones per sport | yes |
| `get_cycling_ftp` | `getCyclingFtp()`: the latest cycling functional threshold power | yes |
| `get_lactate_threshold` | `getLactateThreshold()`: the latest lactate threshold entries (heart rate and speed) | yes |
| `get_critical_swim_speed` | `getCriticalSwimSpeed(date)`: the latest critical swim speed (an empty answer when there is no swim data) |  |
