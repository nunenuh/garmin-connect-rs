//! Workout bodies for `addWorkout`: the `Running` template and the generic detail path
//! (`dist/garmin/workouts/Running.js`, `templates/RunningTemplate.js` and
//! `GarminConnect.js:324-365`, garmin-connect 1.6.2).

use serde_json::{json, Map, Number, Value};
use std::fmt;

/// The description `addWorkout` puts on a workout that has none.
pub(crate) const DEFAULT_DESCRIPTION: &str = "Added by garmin-connect for Node.js";

/// What `addWorkout` takes: the original tells the two apart with `instanceof Running`.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Workout {
    /// A `Running` built from the template.
    Running(Running),
    /// Any other workout (an `IWorkoutDetail`): the server-owned keys `workoutId`,
    /// `ownerId`, `updatedDate`, `createdDate` and `author` are dropped before it is sent.
    Detail(Map<String, Value>),
}

/// The original's `Running` workout: one distance step on the running template.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Running {
    description: Option<String>,
    workout_id: Option<Value>,
    name: String,
    /// `endConditionValue`, already rounded; `None` is the template's `null`.
    distance: Option<f64>,
}

impl Running {
    /// A fresh template: no name, no distance.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The `name` getter: the workout name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The `name` setter.
    pub fn set_name(&mut self, name: &str) {
        name.clone_into(&mut self.name);
    }

    /// The `distance` getter: meters, or `0` when none was set (`endConditionValue || 0`).
    #[must_use]
    pub fn distance(&self) -> f64 {
        match self.distance {
            Some(d) if truthy(d) => d,
            _ => 0.0,
        }
    }

    /// The `distance` setter: stores `Math.round(meters)`.
    pub fn set_distance(&mut self, meters: f64) {
        self.distance = Some(js_round(meters));
    }

    /// The `description` setter.
    pub fn set_description(&mut self, description: &str) {
        self.description = Some(description.to_owned());
    }

    /// The `workoutId` setter.
    pub fn set_workout_id(&mut self, id: impl Into<Value>) {
        self.workout_id = Some(id.into());
    }

    /// `isValid()`: a name and a non-zero distance.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        !self.name.is_empty() && self.distance() != 0.0
    }

    /// `toJson()`: the template's data, in its key order. `description` and `workoutId`
    /// are `undefined` in the template, so they are left out until set.
    #[must_use]
    pub fn to_json(&self) -> Value {
        Value::Object(self.data())
    }

    fn data(&self) -> Map<String, Value> {
        let mut m = Map::new();
        if let Some(d) = &self.description {
            m.insert("description".into(), json!(d));
        }
        if let Some(id) = &self.workout_id {
            m.insert("workoutId".into(), id.clone());
        }
        m.insert(
            "sportType".into(),
            json!({"sportTypeId": 1, "sportTypeKey": "running"}),
        );
        m.insert("workoutName".into(), json!(self.name));
        m.insert(
            "workoutSegments".into(),
            json!([{
                "segmentOrder": 1,
                "sportType": {"sportTypeId": 1, "sportTypeKey": "running"},
                "workoutSteps": [{
                    "type": "ExecutableStepDTO",
                    "stepId": null,
                    "stepOrder": 1,
                    "childStepId": null,
                    "description": null,
                    "stepType": {"stepTypeId": 3, "stepTypeKey": "interval"},
                    "endCondition": {"conditionTypeKey": "distance", "conditionTypeId": 3},
                    "preferredEndConditionUnit": {"unitKey": "kilometer"},
                    "endConditionValue": self.distance.map_or(Value::Null, number),
                    "endConditionCompare": null,
                    "endConditionZone": null,
                    "targetType": {"workoutTargetTypeId": 1, "workoutTargetTypeKey": "no.target"},
                    "targetValueOne": null,
                    "targetValueTwo": null,
                    "zoneNumber": null
                }]
            }]),
        );
        m
    }

    /// The request body `addWorkout` builds for this workout.
    pub(crate) fn body(&self) -> Value {
        if self.is_valid() {
            // `description` is the template's first key, so the default takes that place.
            let mut with_default = self.clone();
            if with_default
                .description
                .as_deref()
                .is_none_or(str::is_empty)
            {
                with_default.description = Some(DEFAULT_DESCRIPTION.to_owned());
            }
            return Value::Object(with_default.data());
        }
        let data = self.data();
        // An invalid Running is not rejected: the original falls to the generic path and
        // posts the instance's own enumerable keys (`data`) plus the default description.
        let mut wrapper = Map::new();
        wrapper.insert("data".into(), Value::Object(data));
        wrapper.insert("description".into(), json!(DEFAULT_DESCRIPTION));
        Value::Object(wrapper)
    }
}

/// `toString()`: `<name>, <distance / 1000 to 2 decimals>km`.
impl fmt::Display for Running {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}, {}km",
            self.name,
            to_fixed_2(self.distance() / 1000.0)
        )
    }
}

/// The body `addWorkout` sends for a generic detail.
pub(crate) fn detail_body(detail: &Map<String, Value>) -> Value {
    let mut m = detail.clone();
    for key in [
        "workoutId",
        "ownerId",
        "updatedDate",
        "createdDate",
        "author",
    ] {
        m.shift_remove(key);
    }
    if m.get("description").is_none_or(falsy) {
        m.insert("description".into(), json!(DEFAULT_DESCRIPTION));
    }
    js_numbers(Value::Object(m))
}

/// JavaScript falsiness of a JSON value.
fn falsy(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::Bool(b) => !b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x == 0.0),
        Value::String(s) => s.is_empty(),
        Value::Array(_) | Value::Object(_) => false,
    }
}

fn truthy(x: f64) -> bool {
    x != 0.0 && !x.is_nan()
}

/// `Math.round`: ties go toward positive infinity (Rust's `round` goes away from zero).
pub(crate) fn js_round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let f = x.floor();
    if x - f >= 0.5 {
        f + 1.0
    } else {
        f
    }
}

/// A number as `JSON.stringify` writes it: whole numbers without `.0`, NaN and
/// infinities as `null`.
#[allow(
    clippy::cast_possible_truncation,
    reason = "guarded: a whole number below 2^53 fits an i64"
)]
pub(crate) fn number(x: f64) -> Value {
    if !x.is_finite() {
        Value::Null
    } else if x.fract() == 0.0 && x.abs() < 9_007_199_254_740_992.0 {
        Value::Number(Number::from(x as i64))
    } else {
        Number::from_f64(x).map_or(Value::Null, Value::Number)
    }
}

/// Write every whole float as an integer, as `JSON.stringify` does (`3.0` is `3` in JS).
fn js_numbers(v: Value) -> Value {
    match v {
        Value::Number(n) if n.is_f64() => number(n.as_f64().unwrap_or(f64::NAN)),
        Value::Array(a) => Value::Array(a.into_iter().map(js_numbers).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, js_numbers(v))).collect()),
        other => other,
    }
}

/// `Number.prototype.toFixed(2)`: round half up on the exact decimal value.
fn to_fixed_2(x: f64) -> String {
    if !x.is_finite() {
        return if x.is_nan() {
            "NaN".into()
        } else if x > 0.0 {
            "Infinity".into()
        } else {
            "-Infinity".into()
        };
    }
    let exact = format!("{:.40}", x.abs());
    let (int, frac) = exact.split_once('.').unwrap_or((&exact, ""));
    let mut digits: Vec<u8> = format!("{int}{}", &frac[..2]).bytes().collect();
    if frac.as_bytes()[2] >= b'5' {
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, b'1');
                break;
            }
            i -= 1;
            if digits[i] == b'9' {
                digits[i] = b'0';
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let s = String::from_utf8(digits).unwrap_or_default();
    let (i, f) = s.split_at(s.len() - 2);
    format!("{}{i}.{f}", if x < 0.0 { "-" } else { "" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn js_round_matches_math_round() {
        for (x, want) in [
            (2.5, 3.0),
            (-2.5, -2.0),
            (-3.5, -3.0),
            (0.5, 1.0),
            (-0.4, 0.0),
            (10000.4, 10000.0),
        ] {
            assert_eq!(js_round(x), want, "round({x})");
        }
        // The case where `floor(x + 0.5)` goes wrong.
        assert_eq!(js_round(0.49999999999999994), 0.0);
        assert!(js_round(f64::NAN).is_nan());
        assert_eq!(js_round(f64::INFINITY), f64::INFINITY);
    }

    #[test]
    fn to_fixed_2_matches_number_to_fixed() {
        for (x, want) in [
            (1.5, "1.50"),
            (0.125, "0.13"),
            (-0.125, "-0.13"),
            (1.005, "1.00"),
            (0.0, "0.00"),
            (-0.001, "-0.00"),
            (9.995, "9.99"),
            (99.999, "100.00"),
            (12.0, "12.00"),
            (0.375, "0.38"),
        ] {
            assert_eq!(to_fixed_2(x), want, "{x}.toFixed(2)");
        }
        assert_eq!(to_fixed_2(f64::NAN), "NaN");
    }

    #[test]
    fn whole_floats_are_written_without_a_fraction() {
        let v = js_numbers(json!({"a": 3.0, "b": [1.5, 2.0], "c": {"d": -0.0}}));
        assert_eq!(v.to_string(), r#"{"a":3,"b":[1.5,2],"c":{"d":0}}"#);
    }
}
