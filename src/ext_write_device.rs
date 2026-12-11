//! Device writes: device settings, the primary training device, the primary wearable, and
//! sending the scheduled workouts to the devices. **Checked against a real account** with a
//! single device: settings were rewritten with the values they already had, and the primary
//! setters were given the only device. The requests follow python-garminconnect (see
//! `docs/endpoints.md`).

use crate::client::GarminConnect;
use crate::error::Result;
use crate::ext_args::{checked_id, checked_object};
use crate::ext_write::Verb;
use serde_json::{json, Value};

impl GarminConnect {
    /// `updateDeviceSettings(deviceId, settings)`: write a partial settings object, such as
    /// `{"activityTracking": {"moveAlertEnabled": true}}`. Start from `get_device_settings` and
    /// send only what you change. **Checked against a real account.**
    pub async fn update_device_settings(&self, device_id: u64, settings: &Value) -> Result<Value> {
        const METHOD: &str = "updateDeviceSettings";
        checked_id(METHOD, "deviceId", device_id)?;
        checked_object(METHOD, "settings", settings)?;
        self.write(
            METHOD,
            Verb::Put,
            &format!("/device-service/deviceservice/device-info/settings/{device_id}"),
            Some(settings),
        )
        .await
    }

    /// `setPrimaryTrainingDevice(deviceId)`: choose the device Garmin treats as the primary
    /// training device. **Checked against a real account.**
    pub async fn set_primary_training_device(&self, device_id: u64) -> Result<Value> {
        const METHOD: &str = "setPrimaryTrainingDevice";
        checked_id(METHOD, "deviceId", device_id)?;
        self.write(
            METHOD,
            Verb::Put,
            "/userprofile-service/userprofile/user-settings/primary-training-device",
            Some(&json!({ "deviceId": device_id })),
        )
        .await
    }

    /// `setPrimaryActivityTracker(deviceId)`: choose the primary wearable, the source of daily
    /// health metrics such as steps, stress and sleep. The id is in the path and there is no
    /// body. **Checked against a real account.**
    pub async fn set_primary_activity_tracker(&self, device_id: u64) -> Result<Value> {
        const METHOD: &str = "setPrimaryActivityTracker";
        checked_id(METHOD, "deviceId", device_id)?;
        self.write(
            METHOD,
            Verb::Put,
            &format!(
                "/device-service/deviceservice/device-info/{device_id}/primary-activity-tracker"
            ),
            None,
        )
        .await
    }

    /// `sendScheduledWorkoutsToDevices()`: push every scheduled workout to the devices. No
    /// body. **Checked against a real account.**
    pub async fn send_scheduled_workouts_to_devices(&self) -> Result<Value> {
        self.write(
            "sendScheduledWorkoutsToDevices",
            Verb::Put,
            "/workout-service/schedule/sendtodevices",
            None,
        )
        .await
    }
}
