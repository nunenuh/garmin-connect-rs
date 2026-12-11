//! Activity writes (extensions): edit an activity's name, type, description and favorite flag,
//! several fields at once, create a manual activity, and add or remove a photo. **Fake server
//! only**: the shapes come from python-garminconnect (`docs/endpoints.md`); nothing was sent to
//! Garmin. The activity id is sent as a string, as python-garminconnect sends it.
#![cfg(feature = "unverified-writes")]

mod common;

use common::{last_write, served, served_empty, served_status};
use serde_json::json;

const ID: u64 = 987654;

#[tokio::test]
async fn single_field_edits_put_the_field_with_the_activity_id() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let path = "/activity-service/activity/987654";
    wrote!(
        server,
        gc.set_activity_name(ID, "Morning run"),
        "PUT",
        path,
        None,
        r#"{"activityId":"987654","activityName":"Morning run"}"#
    );
    wrote!(
        server,
        gc.set_activity_description(ID, "felt good"),
        "PUT",
        path,
        None,
        r#"{"activityId":"987654","description":"felt good"}"#
    );
    wrote!(
        server,
        gc.set_activity_type(ID, 6, "trail_running", 17),
        "PUT",
        path,
        None,
        r#"{"activityId":"987654","activityTypeDTO":{"typeId":6,"typeKey":"trail_running","parentTypeId":17}}"#
    );
    wrote!(
        server,
        gc.set_activity_favorite(ID, true),
        "PUT",
        path,
        None,
        r#"{"activityId":"987654","metadataDTO":{"favorite":true}}"#
    );
    wrote!(
        server,
        gc.set_activity_favorite(ID, false),
        "PUT",
        path,
        None,
        r#"{"activityId":"987654","metadataDTO":{"favorite":false}}"#
    );
    assert_eq!(
        last_write(&server).await.content_type.as_deref(),
        Some("application/json")
    );
}

#[tokio::test]
async fn update_activity_puts_the_fields_then_the_activity_id() {
    let (server, gc) = served(json!({"ok": 1})).await;
    wrote!(
        server,
        gc.update_activity(ID, &json!({"activityName": "n", "description": "d"})),
        "PUT",
        "/activity-service/activity/987654",
        None,
        r#"{"activityName":"n","description":"d","activityId":"987654"}"#
    );
    // a field named activityId is overwritten in place, never sent twice
    wrote!(
        server,
        gc.update_activity(ID, &json!({"activityId": 1, "activityName": "n"})),
        "PUT",
        "/activity-service/activity/987654",
        None,
        r#"{"activityId":"987654","activityName":"n"}"#
    );
}

#[tokio::test]
async fn manual_activities_post_to_the_activity_collection() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let payload = json!({"activityName": "x", "summaryDTO": {"duration": 60}});
    wrote!(
        server,
        gc.create_manual_activity_from_json(&payload),
        "POST",
        "/activity-service/activity",
        None,
        r#"{"activityName":"x","summaryDTO":{"duration":60}}"#
    );
    wrote!(
        server,
        gc.create_manual_activity(
            "2025-12-02T10:00:00.000",
            "Europe/Paris",
            "running",
            10.5,
            55,
            "Run"
        ),
        "POST",
        "/activity-service/activity",
        None,
        concat!(
            r#"{"activityTypeDTO":{"typeKey":"running"},"#,
            r#""accessControlRuleDTO":{"typeId":2,"typeKey":"private"},"#,
            r#""timeZoneUnitDTO":{"unitKey":"Europe/Paris"},"activityName":"Run","#,
            r#""metadataDTO":{"autoCalcCalories":true},"#,
            r#""summaryDTO":{"startTimeLocal":"2025-12-02T10:00:00.000","distance":10500.0,"duration":3300}}"#
        )
    );
}

#[tokio::test]
async fn photos_are_uploaded_as_the_file_field_and_removed_by_id() {
    let dir = tempfile::tempdir().unwrap();
    let jpg = dir.path().join("Photo.JPG");
    std::fs::write(&jpg, b"JPEGDATA").unwrap();
    let png = dir.path().join("p.png");
    std::fs::write(&png, b"PNGDATA").unwrap();
    let (server, gc) = served(json!({"ok": 1})).await;
    let got = gc.upload_activity_image(ID, &jpg).await.unwrap();
    assert_eq!(got, json!({"ok": 1}));
    let w = last_write(&server).await;
    assert_eq!(
        (w.method.as_str(), w.path.as_str()),
        ("POST", "/activity-service/activity/987654/image")
    );
    assert!(w
        .content_type
        .as_deref()
        .unwrap()
        .starts_with("multipart/form-data; boundary="));
    assert!(
        w.body.contains(r#"name="file"; filename="Photo.JPG""#),
        "{}",
        w.body
    );
    assert!(w.body.contains("Content-Type: image/jpeg"), "{}", w.body);
    assert!(w.body.contains("JPEGDATA"));
    let jpeg = dir.path().join("p.jpeg");
    std::fs::write(&jpeg, b"JPEGTWO").unwrap();
    gc.upload_activity_image(ID, &jpeg).await.unwrap();
    let w = last_write(&server).await;
    assert!(w.body.contains("Content-Type: image/jpeg"), "{}", w.body);
    assert!(w.body.contains("JPEGTWO"));
    gc.upload_activity_image(ID, &png).await.unwrap();
    let w = last_write(&server).await;
    assert!(w.body.contains("Content-Type: image/png"), "{}", w.body);
    assert!(w.body.contains("PNGDATA"));

    wrote!(
        server,
        gc.delete_activity_image(ID, "0b9f1c2e-3d4a-4b5c-8d6e-7f8091a2b3c4"),
        "DELETE",
        "/activity-service/activity/987654/image/0b9f1c2e-3d4a-4b5c-8d6e-7f8091a2b3c4",
        None,
        ""
    );
    // Garmin's own image ids are 32 hex characters with no dashes
    wrote!(
        server,
        gc.delete_activity_image(ID, "0b9f1c2e3d4a4b5c8d6e7f8091a2b3c4"),
        "DELETE",
        "/activity-service/activity/987654/image/0b9f1c2e3d4a4b5c8d6e7f8091a2b3c4",
        None,
        ""
    );
}

#[tokio::test]
async fn bad_arguments_are_rejected_before_any_request() {
    let dir = tempfile::tempdir().unwrap();
    let gif = dir.path().join("a.gif");
    std::fs::write(&gif, b"x").unwrap();
    let missing = dir.path().join("none.jpg");
    let (server, gc) = served(json!({"ok": 1})).await;
    let object = json!({"a": 1});
    let cases = vec![
        (
            "setActivityName",
            gc.set_activity_name(0, "n").await.unwrap_err(),
        ),
        (
            "setActivityDescription",
            gc.set_activity_description(0, "d").await.unwrap_err(),
        ),
        (
            "setActivityType",
            gc.set_activity_type(0, 1, "k", 2).await.unwrap_err(),
        ),
        (
            "setActivityFavorite",
            gc.set_activity_favorite(0, true).await.unwrap_err(),
        ),
        (
            "updateActivity",
            gc.update_activity(0, &object).await.unwrap_err(),
        ),
        (
            "updateActivity",
            gc.update_activity(1, &json!({})).await.unwrap_err(),
        ),
        (
            "updateActivity",
            gc.update_activity(1, &json!([1])).await.unwrap_err(),
        ),
        (
            "updateActivity",
            gc.update_activity(1, &json!({"": 1})).await.unwrap_err(),
        ),
        (
            "createManualActivityFromJson",
            gc.create_manual_activity_from_json(&json!({}))
                .await
                .unwrap_err(),
        ),
        (
            "createManualActivity",
            gc.create_manual_activity("", "UTC", "running", 1.0, 1, "n")
                .await
                .unwrap_err(),
        ),
        (
            "createManualActivity",
            gc.create_manual_activity("2025-12-02T10:00:00.000", "", "running", 1.0, 1, "n")
                .await
                .unwrap_err(),
        ),
        (
            "createManualActivity",
            gc.create_manual_activity("2025-12-02T10:00:00.000", "UTC", "", 1.0, 1, "n")
                .await
                .unwrap_err(),
        ),
        (
            "createManualActivity",
            gc.create_manual_activity(
                "2025-12-02T10:00:00.000",
                "UTC",
                "running",
                f64::NAN,
                1,
                "n",
            )
            .await
            .unwrap_err(),
        ),
        (
            "createManualActivity",
            gc.create_manual_activity("2025-12-02T10:00:00.000", "UTC", "running", -1.0, 1, "n")
                .await
                .unwrap_err(),
        ),
        (
            "uploadActivityImage",
            gc.upload_activity_image(0, &gif).await.unwrap_err(),
        ),
        (
            "uploadActivityImage",
            gc.upload_activity_image(1, &gif).await.unwrap_err(),
        ),
        (
            "uploadActivityImage",
            gc.upload_activity_image(1, &missing).await.unwrap_err(),
        ),
        (
            "deleteActivityImage",
            gc.delete_activity_image(0, "0b9f1c2e-3d4a-4b5c-8d6e-7f8091a2b3c4")
                .await
                .unwrap_err(),
        ),
        (
            "deleteActivityImage",
            gc.delete_activity_image(1, "not-a-uuid").await.unwrap_err(),
        ),
        (
            "deleteActivityImage",
            gc.delete_activity_image(1, "../../x").await.unwrap_err(),
        ),
        (
            "deleteActivityImage",
            gc.delete_activity_image(1, "0b9f1c2e-3d4a-4b5c-8d6e-7f8091a2b3c4a")
                .await
                .unwrap_err(),
        ),
    ];
    for (name, err) in cases {
        assert!(
            err.to_string().starts_with(&format!("Error in {name}: ")),
            "{err}"
        );
    }
    assert_eq!(
        gc.upload_activity_image(1, &gif)
            .await
            .unwrap_err()
            .to_string(),
        "Error in uploadActivityImage: Invalid image file type '.gif'. Allowed: .jpeg, .jpg, .png"
    );
    assert_eq!(
        gc.set_activity_name(0, "n").await.unwrap_err().to_string(),
        "Error in setActivityName: Missing activityId"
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
        gc.set_activity_name(ID, "n").await.unwrap_err().to_string(),
        "Error in setActivityName: ERROR: (500), Internal Server Error, {\"error\":\"boom\"}"
    );
    for (name, err) in [
        (
            "updateActivity",
            gc.update_activity(ID, &json!({"a": 1})).await.unwrap_err(),
        ),
        (
            "createManualActivityFromJson",
            gc.create_manual_activity_from_json(&json!({"a": 1}))
                .await
                .unwrap_err(),
        ),
        (
            "deleteActivityImage",
            gc.delete_activity_image(ID, "0b9f1c2e-3d4a-4b5c-8d6e-7f8091a2b3c4")
                .await
                .unwrap_err(),
        ),
    ] {
        assert!(
            err.to_string().starts_with(&format!("Error in {name}: ")),
            "{err}"
        );
    }
    let (_server, gc) = served_empty().await;
    assert_eq!(gc.set_activity_favorite(ID, true).await.unwrap(), json!(""));
    assert_eq!(
        gc.delete_activity_image(ID, "0b9f1c2e-3d4a-4b5c-8d6e-7f8091a2b3c4")
            .await
            .unwrap(),
        json!("")
    );
}
