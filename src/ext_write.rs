//! Writes that go beyond the JavaScript original. **None of them has been run against a real
//! account**: each request follows python-garminconnect (see `docs/endpoints.md`) and is tested
//! against a fake server only. They wrap every error as `Error in <method>: <message>`, and an
//! empty 2xx answer is the empty string, as for the reads.

use crate::client::GarminConnect;
use crate::error::{Error, Result};
use chrono::{DateTime, Utc};
use serde_json::{json, Map, Value};

/// How a write is sent.
#[derive(Clone, Copy)]
pub(crate) enum Verb {
    Post,
    Put,
    Delete,
}

/// An id Garmin hands out is positive: `0` is the missing id.
pub(crate) fn checked_id(method: &'static str, what: &'static str, id: u64) -> Result<()> {
    if id == 0 {
        return Err(Error::InMethod {
            method,
            message: format!("Missing {what}"),
        });
    }
    Ok(())
}

pub(crate) fn invalid(method: &'static str, message: &str) -> Error {
    Error::InMethod {
        method,
        message: message.to_owned(),
    }
}

/// A calendar item type key such as `workout` or `note`.
fn checked_item_type(method: &'static str, item_type: &str) -> Result<()> {
    if !item_type.is_empty()
        && item_type
            .chars()
            .all(|c| c.is_ascii_alphabetic() || c == '_' || c == '-')
    {
        return Ok(());
    }
    Err(invalid(
        method,
        "itemType must be an item type key such as 'workout'",
    ))
}

pub(crate) fn checked_object(
    method: &'static str,
    what: &'static str,
    value: &Value,
) -> Result<()> {
    match value {
        Value::Object(map) if !map.is_empty() => Ok(()),
        _ => Err(invalid(
            method,
            &format!("{what} must be a non-empty object"),
        )),
    }
}

pub(crate) fn checked_name(method: &'static str, name: &str) -> Result<()> {
    if name.trim().is_empty() {
        return Err(invalid(method, "name must be a non-empty string"));
    }
    Ok(())
}

impl GarminConnect {
    /// Send a write to `path` on the API host, wrapping errors under `method`.
    pub(crate) async fn write(
        &self,
        method: &'static str,
        verb: Verb,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value> {
        let url = self.urls.api_path(path);
        let answer = match verb {
            Verb::Post => self.client.post(&url, body).await,
            Verb::Put => self.client.put(&url, body).await,
            Verb::Delete => match body {
                Some(data) => self.client.delete_json(&url, data).await,
                None => self.client.delete_verb(&url).await,
            },
        };
        answer.map_err(|e| Error::InMethod {
            method,
            message: e.to_string(),
        })
    }

    /// `scheduleWorkout(workoutId, date)`: put a workout on a day of the calendar. The answer
    /// carries the id of the scheduled entry, which `unschedule_workout` takes. **Not run against
    /// a real account.**
    pub async fn schedule_workout(&self, workout_id: u64, date: DateTime<Utc>) -> Result<Value> {
        const METHOD: &str = "scheduleWorkout";
        checked_id(METHOD, "workoutId", workout_id)?;
        let body = json!({ "date": self.date_string(Some(date)) });
        self.write(
            METHOD,
            Verb::Post,
            &format!("/workout-service/schedule/{workout_id}"),
            Some(&body),
        )
        .await
    }

    /// `unscheduleWorkout(scheduledWorkoutId)`: take a scheduled workout off the calendar,
    /// keeping the workout itself. **Not run against a real account.**
    pub async fn unschedule_workout(&self, scheduled_workout_id: u64) -> Result<Value> {
        const METHOD: &str = "unscheduleWorkout";
        checked_id(METHOD, "scheduledWorkoutId", scheduled_workout_id)?;
        self.write(
            METHOD,
            Verb::Delete,
            &format!("/workout-service/schedule/{scheduled_workout_id}"),
            None,
        )
        .await
    }

    /// `moveCalendarItem(itemType, itemId, date, item)`: move a calendar item (an `itemType`
    /// such as `workout` or `note`) to another day. The item, if given, is sent back with its
    /// new `date`. **Not run against a real account.**
    pub async fn move_calendar_item(
        &self,
        item_type: &str,
        item_id: u64,
        date: DateTime<Utc>,
        item: Option<&Value>,
    ) -> Result<Value> {
        const METHOD: &str = "moveCalendarItem";
        checked_item_type(METHOD, item_type)?;
        checked_id(METHOD, "itemId", item_id)?;
        let day = self.date_string(Some(date));
        let mut body: Map<String, Value> = match item {
            Some(Value::Object(map)) => map.clone(),
            Some(_) => return Err(invalid(METHOD, "item must be an object")),
            None => Map::new(),
        };
        body.insert("date".to_owned(), Value::String(day.clone()));
        self.write(
            METHOD,
            Verb::Put,
            &format!("/calendar-service/calendarItem/{item_type}/{item_id}/date/{day}"),
            Some(&Value::Object(body)),
        )
        .await
    }

    /// `createCalendarEvent(event)`: create a race or goal event from a full event object, shaped
    /// like what the calendar returns for one. **Not run against a real account.**
    pub async fn create_calendar_event(&self, event: &Value) -> Result<Value> {
        const METHOD: &str = "createCalendarEvent";
        checked_object(METHOD, "event", event)?;
        self.write(METHOD, Verb::Post, "/calendar-service/event", Some(event))
            .await
    }

    /// `updateCalendarEvent(eventId, event)`: replace an event with a full event object.
    /// **Not run against a real account.**
    pub async fn update_calendar_event(&self, event_id: u64, event: &Value) -> Result<Value> {
        const METHOD: &str = "updateCalendarEvent";
        checked_id(METHOD, "eventId", event_id)?;
        checked_object(METHOD, "event", event)?;
        self.write(
            METHOD,
            Verb::Put,
            &format!("/calendar-service/event/{event_id}"),
            Some(event),
        )
        .await
    }

    /// `deleteCalendarEvent(eventId)`. **Not run against a real account.**
    pub async fn delete_calendar_event(&self, event_id: u64) -> Result<Value> {
        const METHOD: &str = "deleteCalendarEvent";
        checked_id(METHOD, "eventId", event_id)?;
        self.write(
            METHOD,
            Verb::Delete,
            &format!("/calendar-service/event/{event_id}"),
            None,
        )
        .await
    }

    /// `createCalendarNote(date, name, content)`: add a note to a day; the answer is the note
    /// with its `id`. **Not run against a real account** (python-garminconnect says it ran this
    /// one live).
    pub async fn create_calendar_note(
        &self,
        date: DateTime<Utc>,
        name: &str,
        content: &str,
    ) -> Result<Value> {
        const METHOD: &str = "createCalendarNote";
        checked_name(METHOD, name)?;
        let body = json!({
            "noteName": name,
            "content": content,
            "date": self.date_string(Some(date)),
        });
        self.write(METHOD, Verb::Post, "/calendar-service/note", Some(&body))
            .await
    }

    /// `updateCalendarNote(noteId, date, name, content)`: change a note's day, name or content.
    /// **Not run against a real account.**
    pub async fn update_calendar_note(
        &self,
        note_id: u64,
        date: DateTime<Utc>,
        name: &str,
        content: &str,
    ) -> Result<Value> {
        const METHOD: &str = "updateCalendarNote";
        checked_id(METHOD, "noteId", note_id)?;
        checked_name(METHOD, name)?;
        let body = json!({
            "id": note_id,
            "noteName": name,
            "content": content,
            "date": self.date_string(Some(date)),
        });
        self.write(
            METHOD,
            Verb::Put,
            &format!("/calendar-service/note/{note_id}"),
            Some(&body),
        )
        .await
    }

    /// `deleteCalendarNote(noteId)`. **Not run against a real account.**
    pub async fn delete_calendar_note(&self, note_id: u64) -> Result<Value> {
        const METHOD: &str = "deleteCalendarNote";
        checked_id(METHOD, "noteId", note_id)?;
        self.write(
            METHOD,
            Verb::Delete,
            &format!("/calendar-service/note/{note_id}"),
            None,
        )
        .await
    }
}
