//! Goal and zone writes. The step goal and the zones were **checked against a real account**
//! (the zones rewritten with the values they already had); `set_daily_goal` is behind the
//! `unverified-writes` feature, as no read shows a daily goal. The requests follow python-garminconnect (see
//! `docs/endpoints.md`). The step goal and the zones are sent as whole objects, so the step
//! goal is read first.

use crate::client::GarminConnect;
use crate::error::Result;
use crate::ext_args::invalid;
use crate::ext_write::Verb;
use chrono::{DateTime, Utc};
use serde_json::{json, Map, Value};

fn zone_list(method: &'static str, zones: &[Value]) -> Result<Value> {
    if zones.is_empty() || !zones.iter().all(Value::is_object) {
        return Err(invalid(
            method,
            "zones must be a non-empty list of zone objects",
        ));
    }
    Ok(Value::Array(zones.to_vec()))
}

impl GarminConnect {
    /// `setStepsGoal(steps, date)`: set a manual step goal for a day (no date means today), or
    /// with `None` or `0` go back to the device's automatic goal. It reads the day's goal, changes
    /// `userGoal` and `userGoalCategory` and sends the whole object back. **Checked against a real account.**
    pub async fn set_steps_goal(
        &self,
        steps: Option<u32>,
        date: Option<DateTime<Utc>>,
    ) -> Result<Value> {
        const METHOD: &str = "setStepsGoal";
        let day = self.date_string(date);
        let path = format!("/wellness-service/wellness/wellness-goals/consolidated/steps/{day}");
        let current = self.read(METHOD, &path, &[]).await?;
        let mut goal = match current {
            Value::Object(map) => map,
            _ => {
                let mut map = Map::new();
                map.insert("goalType".to_owned(), json!("STEPS"));
                map
            }
        };
        let (user_goal, category) = match steps {
            Some(n) if n > 0 => (n, "manual"),
            _ => (0, "my-auto"),
        };
        goal.insert("userGoal".to_owned(), json!(user_goal));
        goal.insert("userGoalCategory".to_owned(), json!(category));
        self.write(METHOD, Verb::Put, &path, Some(&Value::Object(goal)))
            .await
    }

    /// `updateHeartRateZones(zones)`: write the heart rate zones of one or more sports. Each zone
    /// object is shaped like `get_heart_rate_zones` returns it (`sport`, `trainingMethod`,
    /// `maxHeartRateUsed`, `zone1Floor` to `zone5Floor`, ...): read them, change what you need and
    /// pass the changed sports. **Checked against a real account.**
    pub async fn update_heart_rate_zones(&self, zones: &[Value]) -> Result<Value> {
        const METHOD: &str = "updateHeartRateZones";
        let body = zone_list(METHOD, zones)?;
        self.write(
            METHOD,
            Verb::Put,
            "/biometric-service/heartRateZones/",
            Some(&body),
        )
        .await
    }

    /// `updatePowerZones(zones)`: write the power zones of one or more sports (`sport`,
    /// `functionalThresholdPower`, `zone1Floor` to `zone7Floor`), shaped like `get_power_zones`
    /// returns them. **Checked against a real account.**
    pub async fn update_power_zones(&self, zones: &[Value]) -> Result<Value> {
        const METHOD: &str = "updatePowerZones";
        let body = zone_list(METHOD, zones)?;
        self.write(
            METHOD,
            Verb::Put,
            "/biometric-service/powerZones/all",
            Some(&body),
        )
        .await
    }
}
