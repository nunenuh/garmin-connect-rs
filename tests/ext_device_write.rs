//! Device writes (extensions): device settings, the primary training device, the primary
//! wearable, and sending scheduled workouts to the devices. **Fake server only**: the shapes come
//! from python-garminconnect (`docs/endpoints.md`); nothing was sent to Garmin.
#![cfg(feature = "unverified-writes")]

mod common;

use common::{served, served_empty, served_status};
use serde_json::json;

#[tokio::test]
async fn device_writes_send_the_documented_requests() {
    let (server, gc) = served(json!({"ok": 1})).await;
    wrote!(
        server,
        gc.update_device_settings(
            123,
            &json!({"activityTracking": {"moveAlertEnabled": true}})
        ),
        "PUT",
        "/device-service/deviceservice/device-info/settings/123",
        None,
        r#"{"activityTracking":{"moveAlertEnabled":true}}"#
    );
    wrote!(
        server,
        gc.set_primary_training_device(123),
        "PUT",
        "/userprofile-service/userprofile/user-settings/primary-training-device",
        None,
        r#"{"deviceId":123}"#
    );
    wrote!(
        server,
        gc.set_primary_activity_tracker(123),
        "PUT",
        "/device-service/deviceservice/device-info/123/primary-activity-tracker",
        None,
        ""
    );
    wrote!(
        server,
        gc.send_scheduled_workouts_to_devices(),
        "PUT",
        "/workout-service/schedule/sendtodevices",
        None,
        ""
    );
}

#[tokio::test]
async fn bad_arguments_are_rejected_before_any_request() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let cases = vec![
        (
            "updateDeviceSettings",
            gc.update_device_settings(0, &json!({"a": 1}))
                .await
                .unwrap_err(),
        ),
        (
            "updateDeviceSettings",
            gc.update_device_settings(1, &json!({})).await.unwrap_err(),
        ),
        (
            "updateDeviceSettings",
            gc.update_device_settings(1, &json!([1])).await.unwrap_err(),
        ),
        (
            "setPrimaryTrainingDevice",
            gc.set_primary_training_device(0).await.unwrap_err(),
        ),
        (
            "setPrimaryActivityTracker",
            gc.set_primary_activity_tracker(0).await.unwrap_err(),
        ),
    ];
    for (name, err) in cases {
        assert!(
            err.to_string().starts_with(&format!("Error in {name}: ")),
            "{err}"
        );
    }
    assert_eq!(
        gc.set_primary_activity_tracker(0)
            .await
            .unwrap_err()
            .to_string(),
        "Error in setPrimaryActivityTracker: Missing deviceId"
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
        gc.send_scheduled_workouts_to_devices().await.unwrap_err().to_string(),
        "Error in sendScheduledWorkoutsToDevices: ERROR: (500), Internal Server Error, {\"error\":\"boom\"}"
    );
    for (name, err) in [
        (
            "updateDeviceSettings",
            gc.update_device_settings(1, &json!({"a": 1}))
                .await
                .unwrap_err(),
        ),
        (
            "setPrimaryTrainingDevice",
            gc.set_primary_training_device(1).await.unwrap_err(),
        ),
        (
            "setPrimaryActivityTracker",
            gc.set_primary_activity_tracker(1).await.unwrap_err(),
        ),
    ] {
        assert!(
            err.to_string().starts_with(&format!("Error in {name}: ")),
            "{err}"
        );
    }
    let (_server, gc) = served_empty().await;
    assert_eq!(gc.set_primary_activity_tracker(1).await.unwrap(), json!(""));
    assert_eq!(
        gc.send_scheduled_workouts_to_devices().await.unwrap(),
        json!("")
    );
}
