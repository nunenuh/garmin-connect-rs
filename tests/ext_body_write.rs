//! Weigh-in and blood-pressure writes (extensions). **Fake server only**: the shapes come from
//! python-garminconnect (`docs/endpoints.md`); nothing was sent to Garmin. A time is given as an
//! instant plus an IANA time zone (`None` is now); the body carries the local wall clock, the GMT
//! wall clock and, for a weigh-in, the local day. Body composition (a FIT file) is not added.

mod common;

use common::{day9, served, served_empty, served_status};
use garmin_connect::WeightUnit;
use serde_json::json;

#[tokio::test]
async fn a_weigh_in_posts_the_local_and_gmt_times() {
    let (server, gc) = served(json!({"ok": 1})).await;
    wrote!(
        server,
        gc.add_weigh_in(72.5, WeightUnit::Kilograms, day9(), "Asia/Tokyo"),
        "POST",
        "/weight-service/user-weight",
        None,
        concat!(
            r#"{"date":"2025-12-09","dateTimestamp":"2025-12-09T21:00:00.000","#,
            r#""gmtTimestamp":"2025-12-09T12:00:00.000","unitKey":"kg","sourceType":"MANUAL","value":72.5}"#
        )
    );
    // the local day is not the UTC day when the zone is far enough east
    wrote!(
        server,
        gc.add_weigh_in(160.0, WeightUnit::Pounds, day9(), "Pacific/Kiritimati"),
        "POST",
        "/weight-service/user-weight",
        None,
        concat!(
            r#"{"date":"2025-12-10","dateTimestamp":"2025-12-10T02:00:00.000","#,
            r#""gmtTimestamp":"2025-12-09T12:00:00.000","unitKey":"lbs","sourceType":"MANUAL","value":160.0}"#
        )
    );
    // no time means now (the test clock reads 2025-12-10T00:00:00Z)
    wrote!(
        server,
        gc.add_weigh_in(70.0, WeightUnit::Kilograms, None, "America/New_York"),
        "POST",
        "/weight-service/user-weight",
        None,
        concat!(
            r#"{"date":"2025-12-09","dateTimestamp":"2025-12-09T19:00:00.000","#,
            r#""gmtTimestamp":"2025-12-10T00:00:00.000","unitKey":"kg","sourceType":"MANUAL","value":70.0}"#
        )
    );
    wrote!(
        server,
        gc.delete_weigh_in(555, day9().unwrap(), "UTC"),
        "DELETE",
        "/weight-service/weight/2025-12-09/byversion/555",
        None,
        ""
    );
}

#[tokio::test]
async fn blood_pressure_is_posted_updated_and_deleted() {
    let (server, gc) = served(json!({"ok": 1})).await;
    wrote!(
        server,
        gc.set_blood_pressure(120, 80, Some(60), day9(), "Asia/Tokyo", "calm"),
        "POST",
        "/bloodpressure-service/bloodpressure",
        None,
        concat!(
            r#"{"measurementTimestampLocal":"2025-12-09T21:00:00.000","#,
            r#""measurementTimestampGMT":"2025-12-09T12:00:00.000","systolic":120,"diastolic":80,"#,
            r#""sourceType":"MANUAL","notes":"calm","pulse":60}"#
        )
    );
    wrote!(
        server,
        gc.set_blood_pressure(130, 85, None, day9(), "UTC", ""),
        "POST",
        "/bloodpressure-service/bloodpressure",
        None,
        concat!(
            r#"{"measurementTimestampLocal":"2025-12-09T12:00:00.000","#,
            r#""measurementTimestampGMT":"2025-12-09T12:00:00.000","systolic":130,"diastolic":85,"#,
            r#""sourceType":"MANUAL","notes":""}"#
        )
    );
    let measurement = json!({"version": 99, "systolic": 120, "diastolic": 80, "notes": "old"});
    wrote!(
        server,
        gc.update_blood_pressure(&measurement, "new"),
        "PUT",
        "/bloodpressure-service/bloodpressure",
        None,
        r#"{"version":99,"systolic":120,"diastolic":80,"notes":"new"}"#
    );
    wrote!(
        server,
        gc.delete_blood_pressure(99, day9().unwrap(), "UTC"),
        "DELETE",
        "/bloodpressure-service/bloodpressure/2025-12-09/99",
        None,
        ""
    );
}

#[tokio::test]
async fn bad_arguments_are_rejected_before_any_request() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let kg = WeightUnit::Kilograms;
    let cases = vec![
        (
            "addWeighIn",
            gc.add_weigh_in(0.0, kg, day9(), "UTC").await.unwrap_err(),
        ),
        (
            "addWeighIn",
            gc.add_weigh_in(-1.0, kg, day9(), "UTC").await.unwrap_err(),
        ),
        (
            "addWeighIn",
            gc.add_weigh_in(f64::NAN, kg, day9(), "UTC")
                .await
                .unwrap_err(),
        ),
        (
            "addWeighIn",
            gc.add_weigh_in(f64::INFINITY, kg, day9(), "UTC")
                .await
                .unwrap_err(),
        ),
        (
            "addWeighIn",
            gc.add_weigh_in(70.0, kg, day9(), "Nowhere/Land")
                .await
                .unwrap_err(),
        ),
        (
            "deleteWeighIn",
            gc.delete_weigh_in(0, day9().unwrap(), "UTC")
                .await
                .unwrap_err(),
        ),
        (
            "setBloodPressure",
            gc.set_blood_pressure(69, 80, None, day9(), "UTC", "")
                .await
                .unwrap_err(),
        ),
        (
            "setBloodPressure",
            gc.set_blood_pressure(261, 80, None, day9(), "UTC", "")
                .await
                .unwrap_err(),
        ),
        (
            "setBloodPressure",
            gc.set_blood_pressure(120, 39, None, day9(), "UTC", "")
                .await
                .unwrap_err(),
        ),
        (
            "setBloodPressure",
            gc.set_blood_pressure(120, 151, None, day9(), "UTC", "")
                .await
                .unwrap_err(),
        ),
        (
            "setBloodPressure",
            gc.set_blood_pressure(120, 80, Some(19), day9(), "UTC", "")
                .await
                .unwrap_err(),
        ),
        (
            "setBloodPressure",
            gc.set_blood_pressure(120, 80, Some(251), day9(), "UTC", "")
                .await
                .unwrap_err(),
        ),
        (
            "setBloodPressure",
            gc.set_blood_pressure(120, 80, None, day9(), "Nowhere/Land", "")
                .await
                .unwrap_err(),
        ),
        (
            "updateBloodPressure",
            gc.update_blood_pressure(&json!({}), "n").await.unwrap_err(),
        ),
        (
            "updateBloodPressure",
            gc.update_blood_pressure(&json!({"systolic": 1}), "n")
                .await
                .unwrap_err(),
        ),
        (
            "updateBloodPressure",
            gc.update_blood_pressure(&json!({"version": null}), "n")
                .await
                .unwrap_err(),
        ),
        (
            "updateBloodPressure",
            gc.update_blood_pressure(&json!([1]), "n")
                .await
                .unwrap_err(),
        ),
        (
            "deleteBloodPressure",
            gc.delete_blood_pressure(0, day9().unwrap(), "UTC")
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
        gc.set_blood_pressure(69, 80, None, day9(), "UTC", "")
            .await
            .unwrap_err()
            .to_string(),
        "Error in setBloodPressure: systolic must be an int in [70, 260]"
    );
    assert_eq!(
        gc.add_weigh_in(70.0, kg, day9(), "Nowhere/Land")
            .await
            .unwrap_err()
            .to_string(),
        "Error in addWeighIn: Invalid time zone specified: Nowhere/Land"
    );
    // the limits themselves are fine
    for (s, d, p) in [(70, 40, Some(20)), (260, 150, Some(250))] {
        gc.set_blood_pressure(s, d, p, day9(), "UTC", "")
            .await
            .unwrap();
    }
    assert_eq!(
        server.received_requests().await.unwrap().len(),
        2,
        "only the two valid calls were sent"
    );
}

#[tokio::test]
async fn errors_name_the_method_and_an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    assert_eq!(
        gc.delete_weigh_in(1, day9().unwrap(), "UTC")
            .await
            .unwrap_err()
            .to_string(),
        "Error in deleteWeighIn: ERROR: (500), Internal Server Error, {\"error\":\"boom\"}"
    );
    for (name, err) in [
        (
            "addWeighIn",
            gc.add_weigh_in(70.0, WeightUnit::Kilograms, day9(), "UTC")
                .await
                .unwrap_err(),
        ),
        (
            "setBloodPressure",
            gc.set_blood_pressure(120, 80, None, day9(), "UTC", "")
                .await
                .unwrap_err(),
        ),
        (
            "updateBloodPressure",
            gc.update_blood_pressure(&json!({"version": 1}), "n")
                .await
                .unwrap_err(),
        ),
        (
            "deleteBloodPressure",
            gc.delete_blood_pressure(1, day9().unwrap(), "UTC")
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
    assert_eq!(
        gc.delete_blood_pressure(1, day9().unwrap(), "UTC")
            .await
            .unwrap(),
        json!("")
    );
}
