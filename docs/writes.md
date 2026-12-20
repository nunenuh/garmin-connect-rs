# Writes

69 write methods: 7 of the original library and 62 extensions. The column *Real account* says whether the write was run against a real account, with everything reverted ([real-account.md](real-account.md)); the 14 that were not are behind the cargo feature `unverified-writes` and are outside the 1.x promise ([stability.md](stability.md)). Generated from the doc comments by `tools/gen_method_docs.py`.

## The original's own members

| Method | What it does | Real account |
|---|---|---|
| `delete_activity` | `deleteActivity({ activityId })`: DELETE one activity, sent as the original sends it (a POST with `X-Http-Method-Override: DELETE`) | captures of the original only |
| `delete_workout` | `deleteWorkout({ workoutId })`: DELETE one workout, sent as the original sends it (a POST with `X-Http-Method-Override: DELETE`) | captures of the original only |
| `update_weight` | `updateWeight(date, lbs, timezone)`: POST the weight in pounds | captures of the original only |
| `update_hydration_log_ounces` | `updateHydrationLogOunces(date, oz)`: read the profile for its `profileId`, then PUT `{calendarDate, valueInML, userProfileId, timestampLocal}` | captures of the original only |
| `add_workout` | `addWorkout(workout)`: POST the workout | captures of the original only |
| `add_running_workout` | `addRunningWorkout(name, meters, description)`: build a `Running` and add it | captures of the original only |
| `upload_activity` | `uploadActivity(file, format)`: upload a `fit`, `gpx` or `tcx` file | captures of the original only |

## Calendar and scheduled workouts

| Method | What it does | Real account |
|---|---|---|
| `schedule_workout` | `scheduleWorkout(workoutId, date)`: put a workout on a day of the calendar | yes, reverted |
| `unschedule_workout` | `unscheduleWorkout(scheduledWorkoutId)`: take a scheduled workout off the calendar, keeping the workout itself | yes, reverted |
| `move_calendar_item` | `moveCalendarItem(itemType, itemId, date, item)`: move a calendar item (an `itemType` such as `workout` or `note`) to another day | yes, reverted |
| `create_calendar_event` | `createCalendarEvent(event)`: create a race or goal event from a full event object, shaped like what the calendar returns for one | yes, reverted |
| `update_calendar_event` | `updateCalendarEvent(eventId, event)`: replace an event with a full event object | yes, reverted |
| `delete_calendar_event` | `deleteCalendarEvent(eventId)` | yes, reverted |
| `create_calendar_note` | `createCalendarNote(date, name, content)`: add a note to a day; the answer is the note with its `id` | yes, reverted |
| `update_calendar_note` | `updateCalendarNote(noteId, date, name, content)`: change a note's day, name or content | yes, reverted |
| `delete_calendar_note` | `deleteCalendarNote(noteId)` | yes, reverted |

## Activities (writes)

| Method | What it does | Real account |
|---|---|---|
| `update_activity` | `updateActivity(activityId, fields)`: change one or more fields of an activity in one call (`activityName`, `description`, `activityTypeDTO`, `eventTypeDTO`, `metadataDTO`, `accessControlRuleDTO`, ...), with the value shapes `get_activity` shows | yes, reverted |
| `put_activity_raw` | `putActivityRaw(activityId, body)`: PUT `/activity-service/activity/{id}` with `body` exactly as given: no key is added, checked or reordered (`update_activity` puts `activityId` into the body and refuses an empty key) | yes, reverted |
| `set_activity_name` | `setActivityName(activityId, title)` | yes, reverted |
| `set_activity_description` | `setActivityDescription(activityId, description)` | yes, reverted |
| `set_activity_type` | `setActivityType(activityId, typeId, typeKey, parentTypeId)`: the ids and keys are the ones `get_activity_types` lists | yes, reverted |
| `set_activity_favorite` | `setActivityFavorite(activityId, favorite)` | yes, reverted |
| `create_manual_activity_from_json` | `createManualActivityFromJson(payload)`: create an activity from a full activity object | yes, reverted |
| `create_manual_activity` | `createManualActivity(start, timeZone, typeKey, distanceKm, durationMin, name)`: create a private activity by hand | yes, reverted |
| `upload_activity_image` | `uploadActivityImage(activityId, path)`: add a photo (a `.jpg`, `.jpeg` or `.png` file) to an activity | yes, reverted |
| `delete_activity_image` | `deleteActivityImage(activityId, imageId)`: remove a photo; `image_id` is the `imageId` of the image | yes, reverted |

## Weigh-ins and blood pressure

| Method | What it does | Real account |
|---|---|---|
| `add_weigh_in` | `addWeighIn(weight, unit, when, timeZone)`: add a weigh-in (no `when` means now) | yes, reverted |
| `add_weigh_in_raw` | `addWeighInRaw(body)`: POST `/weight-service/user-weight` with `body` exactly as given (`add_weigh_in` builds Garmin's payload and adds `date` and `sourceType`) | endpoint yes, this body fake server only |
| `delete_weigh_in` | `deleteWeighIn(weightPk, date)`: delete one weigh-in; `weight_pk` is the `samplePk` of the weigh-in | yes, reverted |
| `set_blood_pressure` | `setBloodPressure(systolic, diastolic, pulse, when, timeZone, notes)`: add a reading (no `when` means now) | yes, reverted |
| `update_blood_pressure` | `updateBloodPressure(measurement, notes)`: change the note of a reading | yes, reverted |
| `delete_blood_pressure` | `deleteBloodPressure(version, date)`: delete one reading by its `version` | yes, reverted |

## Courses

| Method | What it does | Real account |
|---|---|---|
| `create_course` | `createCourse(course)`: create a course from a full course object (shaped like `convert_activity_to_course` returns it) | yes, reverted |
| `update_course` | `updateCourse(courseId, course)`: replace a course with a full course object | yes, reverted |
| `delete_course` | `deleteCourse(courseId)` | yes, reverted |
| `set_course_favorite` | `setCourseFavorite(courseId, favorite)`: mark a course as favourite, or unmark it | yes, reverted |
| `import_course` | `importCourse(path)`: read a `.gpx`, `.tcx` or `.fit` file into a course draft | yes, reverted |

## Devices

| Method | What it does | Real account |
|---|---|---|
| `update_device_settings` | `updateDeviceSettings(deviceId, settings)`: write a partial settings object, such as `{"activityTracking": {"moveAlertEnabled": true}}` | yes, reverted |
| `set_primary_training_device` | `setPrimaryTrainingDevice(deviceId)`: choose the device Garmin treats as the primary training device | yes, reverted |
| `set_primary_activity_tracker` | `setPrimaryActivityTracker(deviceId)`: choose the primary wearable, the source of daily health metrics such as steps, stress and sleep | yes, reverted |
| `send_scheduled_workouts_to_devices` | `sendScheduledWorkoutsToDevices()`: push every scheduled workout to the devices | yes, reverted |

## Gear

| Method | What it does | Real account |
|---|---|---|
| `create_gear` | `createGear(gear)`: create a piece of gear; the answer is the new gear | yes, reverted |
| `update_gear` | `updateGear(uuid, edit)`: change fields of a piece of gear | yes, reverted |
| `set_gear_status` | `setGearStatus(uuid, status)`: retire a piece of gear or make it active again (dashed uuid) | yes, reverted |
| `delete_gear` | `deleteGear(uuid)` (dashed uuid) | yes, reverted |
| `add_gear_to_activity` | `addGearToActivity(uuid, activityId)`: link gear to an activity | yes, reverted |
| `remove_gear_from_activity` | `removeGearFromActivity(uuid, activityId)`: unlink gear from an activity | yes, reverted |

## Goals and zones

| Method | What it does | Real account |
|---|---|---|
| `set_steps_goal` | `setStepsGoal(steps, date)`: set a manual step goal for a day (no date means today), or with `None` or `0` go back to the device's automatic goal | yes, reverted |
| `update_heart_rate_zones` | `updateHeartRateZones(zones)`: write the heart rate zones of one or more sports | yes, reverted |
| `update_power_zones` | `updatePowerZones(zones)`: write the power zones of one or more sports (`sport`, `functionalThresholdPower`, `zone1Floor` to `zone7Floor`), shaped like `get_power_zones` returns them | yes, reverted |

## Nutrition

| Method | What it does | Real account |
|---|---|---|
| `log_food` | `logFood(date, mealId, foodId, servingId, servings, source, mealTime, locale)`: log a food to a meal of a day | no (feature `unverified-writes`) |
| `update_food_log` | `updateFoodLog(date, logId, edit)`: change the amount, serving, meal or time of a logged food | no (feature `unverified-writes`) |
| `delete_food_logs` | `deleteFoodLogs(date, logIds)`: remove logged foods (and quick adds) from a day | no (feature `unverified-writes`) |
| `quick_add_food` | `quickAddFood(date, mealId, mealTime, quickAdd)`: log calories (and optionally macros in grams) without picking a food | no (feature `unverified-writes`) |
| `create_custom_food` | `createCustomFood(food, locale)`: create a custom food with one serving | no (feature `unverified-writes`) |
| `update_custom_food` | `updateCustomFood(food)`: replace a custom food with a full food object that has its `foodMetaData.foodId` (without the id Garmin would create a new food) | no (feature `unverified-writes`) |
| `delete_custom_food` | `deleteCustomFood(foodId)` | no (feature `unverified-writes`) |
| `create_custom_meal` | `createCustomMeal(name, foods, locale)`: create a custom meal from foods in Garmin's database | no (feature `unverified-writes`) |
| `update_custom_meal` | `updateCustomMeal(meal)`: replace a custom meal with a full meal object that has its `customMealId` | no (feature `unverified-writes`) |
| `delete_custom_meal` | `deleteCustomMeal(customMealId)` | no (feature `unverified-writes`) |

## Sleep

| Method | What it does | Real account |
|---|---|---|
| `set_sleep_note` | `setSleepNote(date, note)`: the note on a day's sleep (`""` sets an empty one) | yes, reverted |
| `delete_sleep_note` | `deleteSleepNote(date)`: remove the note (the night itself cannot be deleted) | yes, reverted |
| `add_nap` | `addNap(start, end, timeZone)`: add a nap of 5 minutes to 3 hours, in whole seconds | yes, reverted |
| `delete_nap` | `deleteNap(date, napStart)`: delete the nap that starts at `nap_start` (whole seconds) on a day | yes, reverted |
| `set_nap_window` | `setNapWindow(date, currentStart, start, end, timeZone)`: move a nap | yes, reverted |

## Not yet run against a real account

| Method | What it does | Real account |
|---|---|---|
| `set_gear_default` | `setGearDefault(activityType, uuid, default)`: make gear the default for an activity type (an upper-case key such as `RUNNING`), or stop it being one | no (feature `unverified-writes`) |
| `set_daily_goal` | `setDailyGoal(goalType, value, date)`: set a daily wellness goal for a day (no date means today): a key such as `INTENSITY_MINUTES`, `FLOORS_CLIMBED`, `HYDRATION` (millilitres) or `WEIGHT_GRAMS`, upper-cased | no (feature `unverified-writes`) |
| `set_sleep_window` | `setSleepWindow(start, end, timeZone)`: change when the night of the day you woke up (the end's day in the zone) started and ended | no (feature `unverified-writes`) |
| `create_sleep_window` | `createSleepWindow(start, end, timeZone)`: add a night to a day that has none | no (feature `unverified-writes`) |
