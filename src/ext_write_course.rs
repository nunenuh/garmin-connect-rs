//! Course writes: create, change, delete, import and favourite a course. **Checked against a
//! real account**, with everything deleted again; the requests follow python-garminconnect (see
//! `docs/endpoints.md`). The two reads that go with them (favourites, and an activity's track as
//! an unsaved course) were confirmed too.

use crate::client::GarminConnect;
use crate::error::{Error, Result};
use crate::ext_args::{checked_id, checked_object, invalid};
use crate::ext_write::Verb;
use crate::http::FilePart;
use serde_json::{json, Value};
use std::path::Path;

impl GarminConnect {
    /// `createCourse(course)`: create a course from a full course object (shaped like
    /// `convert_activity_to_course` returns it). **Checked against a real account.**
    pub async fn create_course(&self, course: &Value) -> Result<Value> {
        const METHOD: &str = "createCourse";
        checked_object(METHOD, "course", course)?;
        self.write(METHOD, Verb::Post, "/course-service/course", Some(course))
            .await
    }

    /// `updateCourse(courseId, course)`: replace a course with a full course object. Checked
    /// against a real account.
    pub async fn update_course(&self, course_id: u64, course: &Value) -> Result<Value> {
        const METHOD: &str = "updateCourse";
        checked_id(METHOD, "courseId", course_id)?;
        checked_object(METHOD, "course", course)?;
        self.write(
            METHOD,
            Verb::Put,
            &format!("/course-service/course/{course_id}"),
            Some(course),
        )
        .await
    }

    /// `deleteCourse(courseId)`. **Checked against a real account.**
    pub async fn delete_course(&self, course_id: u64) -> Result<Value> {
        const METHOD: &str = "deleteCourse";
        checked_id(METHOD, "courseId", course_id)?;
        self.write(
            METHOD,
            Verb::Delete,
            &format!("/course-service/course/{course_id}"),
            None,
        )
        .await
    }

    /// `setCourseFavorite(courseId, favorite)`: mark a course as favourite, or unmark it. Checked
    /// against a real account.
    pub async fn set_course_favorite(&self, course_id: u64, favorite: bool) -> Result<Value> {
        const METHOD: &str = "setCourseFavorite";
        checked_id(METHOD, "courseId", course_id)?;
        if favorite {
            self.write(
                METHOD,
                Verb::Post,
                "/course-service/course/favorites",
                Some(&json!({ "courseId": course_id })),
            )
            .await
        } else {
            self.write(
                METHOD,
                Verb::Delete,
                &format!("/course-service/course/favorites/course/{course_id}"),
                None,
            )
            .await
        }
    }

    /// `importCourse(path)`: read a `.gpx`, `.tcx` or `.fit` file into a course draft. **Checked
    /// against a real account.** The answer is a draft that Garmin has not saved (its `courseId`
    /// is `null`): set `courseName`, `rulePK` (2 is private), `activityTypePk`, `sourceTypeId` and
    /// `startPoint` on it, then send it to `create_course` to keep it.
    pub async fn import_course(&self, path: &Path) -> Result<Value> {
        const METHOD: &str = "importCourse";
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if !matches!(ext.as_str(), "gpx" | "tcx" | "fit") {
            return Err(invalid(
                METHOD,
                "file_path must be a .gpx, .tcx or .fit file",
            ));
        }
        let bytes = tokio::fs::read(path)
            .await
            .map_err(|e| invalid(METHOD, &format!("Failed to read {}: {e}", path.display())))?;
        let filename = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        let part = FilePart {
            field: "file",
            filename: &filename,
            content_type: if ext == "gpx" {
                "application/gpx+xml"
            } else {
                "application/octet-stream"
            },
            bytes: &bytes,
        };
        let url = self.urls.api_path("/course-service/course/import");
        self.client
            .post_multipart(&url, &part)
            .await
            .map_err(|e| Error::wrapped(METHOD, e))
    }
}
