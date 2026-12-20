# The writes on a real account

The 60 extension writes (behind the `unverified-writes` feature) were run against one real Garmin
account on 2026-12-11, with `examples/writes_check.rs`. This page says what ran, what did not,
and what the run found that a fake server had hidden.

## How it was done

- Every object a check creates carries the name `zz-gcrs-test` and is written to a ledger
  outside the repository before anything else happens to it, so a crashed run can be cleaned up
  (`writes_check cleanup`).
- Each family follows one cycle: read the state, write, read it back, revert, read it back, and
  compare with the first read. A check that does not end in "as before" is a failure.
- A final sweep (`writes_check leftovers`) looked for the marker in activities, courses, gear,
  workouts, the calendar, the food log and sleep data, and for the test weigh-in and blood
  pressure reading. It found nothing. The training log that reads this account found no test
  activity either.
- Where a write only changes something that cannot be undone or read back, it was not run.
- The run needs `GARMIN_WRITES_OK=yes-revert-everything` and saved tokens (it never logs in).

## What ran (46 of 60)

| Family | Writes | Cycle |
| --- | --- | --- |
| Calendar notes | create, change, delete | create, find in the month, change, delete; month as before |
| Calendar events | create, change, delete | same, with an event 300 days ahead |
| Workouts | schedule, move, unschedule (the workout itself is a 0.x write) | schedule, find, move, remove |
| Gear (v2) | create, change, clear notes, retire, re-activate, delete, default for an activity type | list as before; defaults as before |
| Gear and an activity | link, unlink | seen on the activity, then not |
| Courses | create from an activity, change, favourite, unfavourite, delete, import a GPX and save it | course and favourite lists as before |
| Weigh-in | add, delete | 61.37 kg found by its `samplePk`, deleted; list as before |
| Blood pressure | add, change the note, delete | 119/79 found by its `version`, deleted; list as before |
| Sleep | note, nap (add, move, delete) | sleep data and naps as before |
| Step goal | set, set back to automatic | goal as before |
| Manual activity | create (two ways), name, description, favourite, type, bulk update, photo up and down, delete | the activity is gone |
| Devices | settings rewritten with the values they have, the two primary-device setters (with the only device), send scheduled workouts | settings and primary device as before |
| Zones | heart rate and power zones rewritten with the values they have | zones as before |

## What did not run (14 of 60)

- **Nutrition (10):** `log_food`, `update_food_log`, `delete_food_logs`, `quick_add_food`, the
  three custom-food and three custom-meal writes. Garmin answers 403 to a write on this account,
  which has no nutrition access. Their requests follow python-garminconnect and nothing more.
- **`set_gear_default`:** answers 404 for every gear and activity type, including one that is
  already a default. Garmin seems to have retired the legacy call. Use `activity_type_keys` of
  `update_gear`, which was checked.
- **`set_daily_goal`:** no read shows a daily goal, so a change could be neither checked nor put
  back.
- **`set_sleep_window`, `create_sleep_window`:** they rewrite or add a recorded night, and a night
  cannot be deleted.

## What the run found

A fake server only repeats what its author believed. These were wrong, and are fixed:

- **Clearing notes:** Garmin answers 400 to `"notes": ""` and takes `null`. `create_gear` and
  `update_gear` now send `null` for empty notes.
- **A write without a body:** `set_gear_status` (a PUT with nothing to send) got 415 because the
  request carried a form `Content-Type`. A body-less POST or PUT now sends no `Content-Type`.
- **Photo ids:** Garmin's `imageId` is 32 hex characters with no dashes. `delete_activity_image`
  refused it as "not a UUID"; it now takes either form.
- **The day of a delete:** the adds take a time zone and file the entry under its day there;
  the deletes took only an instant and read its day in the *process's* zone. With the process in
  UTC, an entry made at 20:00 UTC on the 10th (the 11th in Jakarta) was not deleted by
  `delete_weigh_in`, `delete_blood_pressure` or `delete_nap` called with that same instant: each
  answered 2xx and removed nothing. With the account's day they deleted. The three deletes (and
  `set_nap_window`, which reads the nap list for that day) now take the time zone, as the adds do,
  and read the day in it.
- **Gear activity types:** `activity_type_keys` must be lower-case (`hiking`, not `HIKING`); the
  keys are lower-cased on the way out.
- **A calendar event** needs `eventName`, `date` (less than a year ahead), `eventType`,
  `eventTimeLocal`, `completionTarget`, `eventPrivacy` (`label` `PRIVATE`, `value` 2) and `race`.
- **An imported course** is a draft with a `null` `courseId`. To keep it, set `courseName`,
  `rulePK` (2 is private), `activityTypePk`, `sourceTypeId` and `startPoint`, then `create_course`.
- **Gear on an activity** needs a first-use date before the activity's start (else 400).

Three behaviours of the reads, worth knowing when you compare before and after:

- A gear uuid is read back without dashes, in upper case.
- The read-back can lag a second or two after a write (a gear link took a poll or two to show).
- Some lists have no fixed order: two plain reads of a device's settings, or of the primary
  device's capabilities, differ with nothing written between them.

## Limits of this run

One account, with one device, no nutrition access, and one
run. Writes that take a time zone were given `Asia/Jakarta`; the profile does not expose the account's own zone, so
no other zone was tried. A write that passed here may still behave differently on an account with other devices or
settings, and Garmin can change an endpoint at any time. A same-value rewrite (settings, zones,
the primary device) shows the call is accepted and changes nothing; it does not show that a
different value is accepted.

## Added in 1.1.0 (run on 2026-12-21)

- `get_sleep_data_for_user` and `get_heart_rate_for_user` (reads, three recent days each): both
  answered 200 with an object. The sleep answer has the same top-level keys as `get_sleep_data`'s
  (21), with `dailySleepDTO` filled in; the heart-rate answer has the same top-level keys as
  `get_heart_rate`'s (12). Values were not compared, and none were printed.
- `put_activity_raw` (a write): sent the newest activity's own `activityId` and `activityName`
  back, got 200 with an empty body, and read the name back unchanged. It is the request
  `set_activity_name` sends; what Garmin does with a payload it does not know was not tried.
- The two fixes that change a write (`update_weight`'s `dateTimestamp`, `update_hydration_log_ounces`'s
  `timestampLocal`) were tested against the fake server only; the 2026-12-12 run on a real
  account is what found the shift, and it was not repeated.
