//! Course writes (extensions): create, change, delete, import and favourite a course, plus the
//! two reads that go with them (favourites, and an activity's track as an unsaved course; both
//! confirmed against a real account). **Fake server only** for the writes: the shapes come from
//! python-garminconnect (`docs/endpoints.md`); nothing was sent to Garmin.

mod common;

use common::{last_write, served, served_empty, served_status};
use serde_json::json;

#[tokio::test]
async fn the_two_course_reads_send_the_confirmed_paths() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_course_favorites(),
        "/course-service/course/favorites",
        None
    );
    check!(
        server,
        gc.convert_activity_to_course(987654),
        "/course-service/course/convert/activity/987654",
        None
    );
}

#[tokio::test]
async fn courses_are_created_changed_deleted_and_favourited() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let course = json!({"courseName": "Loop", "activityTypePk": 1, "coursePoints": []});
    wrote!(
        server,
        gc.create_course(&course),
        "POST",
        "/course-service/course",
        None,
        r#"{"courseName":"Loop","activityTypePk":1,"coursePoints":[]}"#
    );
    wrote!(
        server,
        gc.update_course(31, &course),
        "PUT",
        "/course-service/course/31",
        None,
        r#"{"courseName":"Loop","activityTypePk":1,"coursePoints":[]}"#
    );
    wrote!(
        server,
        gc.delete_course(31),
        "DELETE",
        "/course-service/course/31",
        None,
        ""
    );
    wrote!(
        server,
        gc.set_course_favorite(31, true),
        "POST",
        "/course-service/course/favorites",
        None,
        r#"{"courseId":31}"#
    );
    wrote!(
        server,
        gc.set_course_favorite(31, false),
        "DELETE",
        "/course-service/course/favorites/course/31",
        None,
        ""
    );
}

#[tokio::test]
async fn a_course_file_is_imported_as_the_file_field() {
    let dir = tempfile::tempdir().unwrap();
    let gpx = dir.path().join("Route.GPX");
    std::fs::write(&gpx, b"<gpx/>").unwrap();
    let fit = dir.path().join("r.fit");
    std::fs::write(&fit, b"FITDATA").unwrap();
    let tcx = dir.path().join("r.tcx");
    std::fs::write(&tcx, b"<tcx/>").unwrap();
    let (server, gc) = served(json!({"ok": 1})).await;
    assert_eq!(gc.import_course(&gpx).await.unwrap(), json!({"ok": 1}));
    let w = last_write(&server).await;
    assert_eq!(
        (w.method.as_str(), w.path.as_str()),
        ("POST", "/course-service/course/import")
    );
    assert!(w
        .content_type
        .as_deref()
        .unwrap()
        .starts_with("multipart/form-data; boundary="));
    assert!(
        w.body.contains(r#"name="file"; filename="Route.GPX""#),
        "{}",
        w.body
    );
    assert!(
        w.body.contains("Content-Type: application/gpx+xml"),
        "{}",
        w.body
    );
    assert!(w.body.contains("<gpx/>"));
    gc.import_course(&fit).await.unwrap();
    let w = last_write(&server).await;
    assert!(
        w.body.contains("Content-Type: application/octet-stream"),
        "{}",
        w.body
    );
    assert!(w.body.contains("FITDATA"));
    gc.import_course(&tcx).await.unwrap();
    assert!(last_write(&server).await.body.contains("<tcx/>"));
}

#[tokio::test]
async fn bad_arguments_are_rejected_before_any_request() {
    let dir = tempfile::tempdir().unwrap();
    let txt = dir.path().join("a.txt");
    std::fs::write(&txt, b"x").unwrap();
    let none = dir.path().join("none.gpx");
    let (server, gc) = served(json!({"ok": 1})).await;
    let cases = vec![
        (
            "convertActivityToCourse",
            gc.convert_activity_to_course(0).await.unwrap_err(),
        ),
        (
            "createCourse",
            gc.create_course(&json!({})).await.unwrap_err(),
        ),
        (
            "createCourse",
            gc.create_course(&json!([1])).await.unwrap_err(),
        ),
        (
            "updateCourse",
            gc.update_course(0, &json!({"a": 1})).await.unwrap_err(),
        ),
        (
            "updateCourse",
            gc.update_course(1, &json!({})).await.unwrap_err(),
        ),
        ("deleteCourse", gc.delete_course(0).await.unwrap_err()),
        (
            "setCourseFavorite",
            gc.set_course_favorite(0, true).await.unwrap_err(),
        ),
        ("importCourse", gc.import_course(&txt).await.unwrap_err()),
        ("importCourse", gc.import_course(&none).await.unwrap_err()),
        (
            "importCourse",
            gc.import_course(dir.path()).await.unwrap_err(),
        ),
    ];
    for (name, err) in cases {
        assert!(
            err.to_string().starts_with(&format!("Error in {name}: ")),
            "{err}"
        );
    }
    assert_eq!(
        gc.import_course(&txt).await.unwrap_err().to_string(),
        "Error in importCourse: file_path must be a .gpx, .tcx or .fit file"
    );
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "a bad argument sent a request"
    );
}

#[tokio::test]
async fn errors_name_the_method_and_an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    assert_eq!(
        gc.delete_course(1).await.unwrap_err().to_string(),
        "Error in deleteCourse: ERROR: (500), Internal Server Error, {\"error\":\"boom\"}"
    );
    for (name, err) in [
        (
            "createCourse",
            gc.create_course(&json!({"a": 1})).await.unwrap_err(),
        ),
        (
            "setCourseFavorite",
            gc.set_course_favorite(1, false).await.unwrap_err(),
        ),
        (
            "getCourseFavorites",
            gc.get_course_favorites().await.unwrap_err(),
        ),
        (
            "convertActivityToCourse",
            gc.convert_activity_to_course(1).await.unwrap_err(),
        ),
    ] {
        assert!(
            err.to_string().starts_with(&format!("Error in {name}: ")),
            "{err}"
        );
    }
    let (_server, gc) = served_empty().await;
    assert_eq!(gc.delete_course(1).await.unwrap(), json!(""));
    assert_eq!(gc.set_course_favorite(1, true).await.unwrap(), json!(""));
}
