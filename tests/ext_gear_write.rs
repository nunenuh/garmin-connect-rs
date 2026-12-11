//! Gear writes (extensions): create, edit, retire and delete gear, set it as the default for an
//! activity type, and link it to or unlink it from an activity. **Fake server only**: the shapes
//! come from python-garminconnect (`docs/endpoints.md`); nothing was sent to Garmin. Two reads
//! came with them because an edit needs them: the v2 gear list and one v2 gear (confirmed
//! against a real account; v2 takes the dashed uuid).

mod common;

use chrono::{DateTime, Utc};
use common::{client_for, day9, fake_garmin, last_write, served, served_empty, served_status};
use garmin_connect::{GearEdit, GearStatus, NewGear};
use serde_json::{json, Value};
use wiremock::matchers::any;
use wiremock::{Mock, ResponseTemplate};

const DASHED: &str = "0b9f1c2e-3d4a-4b5c-8d6e-7f8091a2b3c4";
const PLAIN: &str = "0b9f1c2e3d4a4b5c8d6e7f8091a2b3c4";

fn day() -> DateTime<Utc> {
    day9().unwrap()
}

#[tokio::test]
async fn creating_gear_posts_the_full_object() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let mut gear = NewGear::new("shoes", "Anta", "A-Flash", "Test", day());
    wrote!(
        server,
        gc.create_gear(&gear),
        "POST",
        "/gear-service/gear/v2",
        None,
        concat!(
            r#"{"uuid":null,"gearType":"SHOES","brand":"Anta","model":"A-Flash","name":"Test","#,
            r#""firstUseDate":"2025-12-09","maxUsageDate":null,"maxUsageDistanceMeters":0,"#,
            r#""maxUsageDurationSeconds":0,"usageType":"DISTANCE","notes":null,"#,
            r#""associatedActivityTypes":[]}"#
        )
    );
    gear.usage_type = "time".to_owned();
    gear.max_usage_distance_km = Some(800.0);
    gear.max_usage_duration_min = Some(90.5);
    gear.notes = "blue".to_owned();
    gear.activity_type_keys = vec!["running".to_owned(), "trail_running".to_owned()];
    wrote!(
        server,
        gc.create_gear(&gear),
        "POST",
        "/gear-service/gear/v2",
        None,
        concat!(
            r#"{"uuid":null,"gearType":"SHOES","brand":"Anta","model":"A-Flash","name":"Test","#,
            r#""firstUseDate":"2025-12-09","maxUsageDate":null,"maxUsageDistanceMeters":800000,"#,
            r#""maxUsageDurationSeconds":5430,"usageType":"TIME","notes":"blue","#,
            r#""associatedActivityTypes":[{"activityTypeKey":"running","defaultGear":true,"preferredGear":false},"#,
            r#"{"activityTypeKey":"trail_running","defaultGear":true,"preferredGear":false}]}"#
        )
    );
    // a threshold rounds to the nearest metre or second, ties to even like python's round()
    gear.max_usage_distance_km = Some(0.0025);
    gear.max_usage_duration_min = Some(1.0 / 120.0 * 3.0);
    let _ = gc.create_gear(&gear).await.unwrap();
    let body: Value = serde_json::from_str(&last_write(&server).await.body).unwrap();
    assert_eq!(body["maxUsageDistanceMeters"], 2);
    assert_eq!(body["maxUsageDurationSeconds"], 2);
}

/// A server that answers every GET with `current` and every other verb with `{"ok": 1}`.
async fn with_gear(current: Value) -> (wiremock::MockServer, garmin_connect::GarminConnect) {
    let server = fake_garmin().await;
    Mock::given(any())
        .and(wiremock::matchers::method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(current))
        .mount(&server)
        .await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": 1})))
        .mount(&server)
        .await;
    let gc = client_for(&server).await;
    (server, gc)
}

#[tokio::test]
async fn editing_gear_reads_it_changes_the_given_fields_and_puts_the_whole_object() {
    let current = json!({
        "uuid": DASHED, "gearType": "SHOES", "brand": "Anta", "model": "A", "name": "Old",
        "firstUseDate": "2024-01-02", "usageType": "DISTANCE", "maxUsageDistanceMeters": 500000,
        "maxUsageDurationSeconds": 0, "notes": "n", "associatedActivityTypes": [],
        "images": [], "distanceUsedMeters": 123
    });
    let (server, gc) = with_gear(current.clone()).await;
    let edit = GearEdit {
        name: Some("New".to_owned()),
        notes: Some("".to_owned()),
        max_usage_distance_km: Some(0.0),
        activity_type_keys: Some(vec!["running".to_owned()]),
        ..GearEdit::default()
    };
    let got = gc.update_gear(DASHED, &edit).await.unwrap();
    // the answer is the gear read again after the edit
    assert_eq!(got, current);
    let reqs = server.received_requests().await.unwrap();
    let seen: Vec<(String, String)> = reqs
        .iter()
        .map(|r| (r.method.to_string(), r.url.path().to_owned()))
        .collect();
    let path = format!("/gear-service/gear/v2/{DASHED}");
    assert_eq!(
        seen,
        vec![
            ("GET".into(), path.clone()),
            ("PUT".into(), path.clone()),
            ("GET".into(), path)
        ]
    );
    assert_eq!(
        String::from_utf8(reqs[1].body.clone()).unwrap(),
        concat!(
            r#"{"uuid":"0b9f1c2e-3d4a-4b5c-8d6e-7f8091a2b3c4","gearType":"SHOES","brand":"Anta","model":"A","name":"New","#,
            r#""firstUseDate":"2024-01-02","usageType":"DISTANCE","maxUsageDistanceMeters":0,"#,
            r#""maxUsageDurationSeconds":0,"notes":null,"#,
            r#""associatedActivityTypes":[{"activityTypeKey":"running","defaultGear":true,"preferredGear":false}],"#,
            r#""images":[],"distanceUsedMeters":123}"#
        )
    );

    // every editable field at once
    let edit = GearEdit {
        name: Some("N".to_owned()),
        brand: Some("B".to_owned()),
        model: Some("M".to_owned()),
        gear_type: Some("bike".to_owned()),
        first_use_date: Some(day()),
        usage_type: Some("time".to_owned()),
        max_usage_distance_km: Some(1.5),
        max_usage_duration_min: Some(2.0),
        notes: Some("x".to_owned()),
        activity_type_keys: Some(vec![]),
    };
    gc.update_gear(DASHED, &edit).await.unwrap();
    let reqs = server.received_requests().await.unwrap();
    let put = reqs
        .iter()
        .rev()
        .find(|r| r.method.as_str() == "PUT")
        .unwrap();
    let sent: Value = serde_json::from_slice(&put.body).unwrap();
    assert_eq!(sent["brand"], "B");
    assert_eq!(sent["model"], "M");
    assert_eq!(sent["gearType"], "BIKE");
    assert_eq!(sent["firstUseDate"], "2025-12-09");
    assert_eq!(sent["usageType"], "TIME");
    assert_eq!(sent["maxUsageDistanceMeters"], 1500);
    assert_eq!(sent["maxUsageDurationSeconds"], 120);
    assert_eq!(sent["associatedActivityTypes"], json!([]));
}

#[tokio::test]
async fn editing_gear_that_is_not_there_sends_no_edit() {
    let (server, gc) = with_gear(json!("")).await;
    let edit = GearEdit {
        name: Some("x".to_owned()),
        ..GearEdit::default()
    };
    assert_eq!(
        gc.update_gear(DASHED, &edit).await.unwrap_err().to_string(),
        format!("Error in updateGear: Gear {DASHED} not found")
    );
    let reqs = server.received_requests().await.unwrap();
    assert_eq!(reqs.len(), 1, "only the read was sent");
}

#[tokio::test]
async fn gear_read_as_an_empty_object_is_not_there_either() {
    let (server, gc) = with_gear(json!({})).await;
    let edit = GearEdit {
        name: Some("x".to_owned()),
        ..GearEdit::default()
    };
    assert!(gc
        .update_gear(DASHED, &edit)
        .await
        .unwrap_err()
        .to_string()
        .ends_with("not found"));
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_threshold_of_zero_removes_it() {
    let (server, gc) = with_gear(
        json!({"uuid": DASHED, "maxUsageDistanceMeters": 5, "maxUsageDurationSeconds": 7}),
    )
    .await;
    let edit = GearEdit {
        max_usage_distance_km: Some(0.0),
        max_usage_duration_min: Some(0.0),
        ..GearEdit::default()
    };
    gc.update_gear(DASHED, &edit).await.unwrap();
    let reqs = server.received_requests().await.unwrap();
    assert_eq!(
        String::from_utf8(reqs[1].body.clone()).unwrap(),
        format!(r#"{{"uuid":"{DASHED}","maxUsageDistanceMeters":0,"maxUsageDurationSeconds":0}}"#)
    );
}

#[tokio::test]
async fn uuids_are_checked_for_shape() {
    let (server, gc) = served(json!({"ok": 1})).await;
    for bad in [
        "0b9f1c2e-3d4a-4b5c-8d6e7-f8091a2b3c4",
        "0b9f1c2e-3d4a4b5c8d6e7f8091a2b3c",
        "0b9f1c2e3d4a4b5c8d6e7f8091a2b3cg",
        "0b9f1c2e-3d4a-4b5c-8d6e-7f8091a2b3cg",
        "",
    ] {
        let err = gc.delete_gear(bad).await.unwrap_err();
        assert_eq!(
            err.to_string(),
            "Error in deleteGear: gearUuid must be a valid UUID",
            "{bad}"
        );
    }
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn status_delete_default_and_links() {
    let (server, gc) = served(json!({"ok": 1})).await;
    wrote!(
        server,
        gc.set_gear_status(DASHED, GearStatus::Retired),
        "PUT",
        format!("/gear-service/gear/v2/{DASHED}/status/RETIRED"),
        None,
        ""
    );
    wrote!(
        server,
        gc.set_gear_status(DASHED, GearStatus::Active),
        "PUT",
        format!("/gear-service/gear/v2/{DASHED}/status/ACTIVE"),
        None,
        ""
    );
    wrote!(
        server,
        gc.delete_gear(DASHED),
        "DELETE",
        format!("/gear-service/gear/v2/{DASHED}"),
        None,
        ""
    );
    #[cfg(feature = "unverified-writes")]
    wrote!(
        server,
        gc.set_gear_default("running", PLAIN, true),
        "PUT",
        format!("/gear-service/gear/{PLAIN}/activityType/RUNNING/default/true"),
        None,
        ""
    );
    #[cfg(feature = "unverified-writes")]
    wrote!(
        server,
        gc.set_gear_default("trail_running", PLAIN, false),
        "DELETE",
        format!("/gear-service/gear/{PLAIN}/activityType/TRAIL_RUNNING"),
        None,
        ""
    );
    wrote!(
        server,
        gc.add_gear_to_activity(PLAIN, 987654),
        "PUT",
        format!("/gear-service/gear/link/{PLAIN}/activity/987654"),
        None,
        ""
    );
    wrote!(
        server,
        gc.remove_gear_from_activity(DASHED, 987654),
        "PUT",
        format!("/gear-service/gear/unlink/{DASHED}/activity/987654"),
        None,
        ""
    );
}

#[tokio::test]
async fn bad_arguments_are_rejected_before_any_request() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let good = || NewGear::new("shoes", "b", "m", "n", day());
    let mut blank_brand = good();
    blank_brand.brand = " ".to_owned();
    let mut blank_model = good();
    blank_model.model = String::new();
    let mut blank_name = good();
    blank_name.name = String::new();
    let mut bad_type = good();
    bad_type.gear_type = "sho es".to_owned();
    let mut bad_usage = good();
    bad_usage.usage_type = "DIST4NCE".to_owned();
    let mut zero_km = good();
    zero_km.max_usage_distance_km = Some(0.0);
    let mut tiny_km = good();
    tiny_km.max_usage_distance_km = Some(0.0001);
    let mut nan_km = good();
    nan_km.max_usage_distance_km = Some(f64::NAN);
    let mut neg_min = good();
    neg_min.max_usage_duration_min = Some(-1.0);
    let mut tiny_min = good();
    tiny_min.max_usage_duration_min = Some(0.001);
    let mut blank_key = good();
    blank_key.activity_type_keys = vec![" ".to_owned()];
    let creates = [
        blank_brand,
        blank_model,
        blank_name,
        bad_type,
        bad_usage,
        zero_km,
        tiny_km,
        nan_km,
        neg_min,
        tiny_min,
        blank_key,
    ];
    assert_eq!(
        gc.create_gear(&creates[5]).await.unwrap_err().to_string(),
        "Error in createGear: max_usage_distance_km must be a positive number"
    );
    for gear in &creates {
        let err = gc.create_gear(gear).await.unwrap_err();
        assert!(
            err.to_string().starts_with("Error in createGear: "),
            "{err}"
        );
    }
    let edit = GearEdit::default();
    let blank = GearEdit {
        name: Some(" ".to_owned()),
        ..GearEdit::default()
    };
    let blank_b = GearEdit {
        brand: Some("".to_owned()),
        ..GearEdit::default()
    };
    let blank_m = GearEdit {
        model: Some("".to_owned()),
        ..GearEdit::default()
    };
    let bad_t = GearEdit {
        gear_type: Some("a b".to_owned()),
        ..GearEdit::default()
    };
    let bad_u = GearEdit {
        usage_type: Some("a b".to_owned()),
        ..GearEdit::default()
    };
    let neg = GearEdit {
        max_usage_distance_km: Some(-1.0),
        ..GearEdit::default()
    };
    let neg_d = GearEdit {
        max_usage_duration_min: Some(-1.0),
        ..GearEdit::default()
    };
    let blank_k = GearEdit {
        activity_type_keys: Some(vec!["".to_owned()]),
        ..GearEdit::default()
    };
    for e in [
        &edit, &blank, &blank_b, &blank_m, &bad_t, &bad_u, &neg, &neg_d, &blank_k,
    ] {
        let err = gc.update_gear(DASHED, e).await.unwrap_err();
        assert!(
            err.to_string().starts_with("Error in updateGear: "),
            "{err}"
        );
    }
    let nope = "not-a-uuid";
    let cases = vec![
        (
            "updateGear",
            gc.update_gear(nope, &blank).await.unwrap_err(),
        ),
        (
            "setGearStatus",
            gc.set_gear_status(nope, GearStatus::Active)
                .await
                .unwrap_err(),
        ),
        ("deleteGear", gc.delete_gear(nope).await.unwrap_err()),
        ("deleteGear", gc.delete_gear("../x").await.unwrap_err()),
        #[cfg(feature = "unverified-writes")]
        (
            "setGearDefault",
            gc.set_gear_default("running", nope, true)
                .await
                .unwrap_err(),
        ),
        #[cfg(feature = "unverified-writes")]
        (
            "setGearDefault",
            gc.set_gear_default("run ning", PLAIN, true)
                .await
                .unwrap_err(),
        ),
        #[cfg(feature = "unverified-writes")]
        (
            "setGearDefault",
            gc.set_gear_default("", PLAIN, true).await.unwrap_err(),
        ),
        (
            "addGearToActivity",
            gc.add_gear_to_activity(nope, 1).await.unwrap_err(),
        ),
        (
            "addGearToActivity",
            gc.add_gear_to_activity(PLAIN, 0).await.unwrap_err(),
        ),
        (
            "removeGearFromActivity",
            gc.remove_gear_from_activity(nope, 1).await.unwrap_err(),
        ),
        (
            "removeGearFromActivity",
            gc.remove_gear_from_activity(PLAIN, 0).await.unwrap_err(),
        ),
        (
            "getGearDetailsV2",
            gc.get_gear_details_v2(nope).await.unwrap_err(),
        ),
        (
            "getGearListV2",
            gc.get_gear_list_v2(-1, 20).await.unwrap_err(),
        ),
        (
            "getGearListV2",
            gc.get_gear_list_v2(0, 0).await.unwrap_err(),
        ),
    ];
    for (name, err) in cases {
        assert!(
            err.to_string().starts_with(&format!("Error in {name}: ")),
            "{err}"
        );
    }
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "a bad argument sent a request"
    );
}

#[tokio::test]
async fn errors_name_the_method_and_an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    assert_eq!(
        gc.delete_gear(DASHED).await.unwrap_err().to_string(),
        "Error in deleteGear: ERROR: (500), Internal Server Error, {\"error\":\"boom\"}"
    );
    for (name, err) in [
        (
            "createGear",
            gc.create_gear(&NewGear::new("shoes", "b", "m", "n", day()))
                .await
                .unwrap_err(),
        ),
        (
            "setGearStatus",
            gc.set_gear_status(DASHED, GearStatus::Active)
                .await
                .unwrap_err(),
        ),
        (
            "addGearToActivity",
            gc.add_gear_to_activity(PLAIN, 1).await.unwrap_err(),
        ),
        (
            "getGearListV2",
            gc.get_gear_list_v2(0, 20).await.unwrap_err(),
        ),
        (
            "updateGear",
            gc.update_gear(
                DASHED,
                &GearEdit {
                    name: Some("x".to_owned()),
                    ..GearEdit::default()
                },
            )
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
    assert_eq!(gc.delete_gear(DASHED).await.unwrap(), json!(""));
    assert_eq!(
        gc.set_gear_status(DASHED, GearStatus::Active)
            .await
            .unwrap(),
        json!("")
    );
}

/// Garmin answers 400 to an empty string for the notes and accepts `null`, so clearing them
/// sends `null` (confirmed against a real account).
#[tokio::test]
async fn empty_notes_are_sent_as_null_never_as_an_empty_string() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let gear = NewGear::new("shoes", "Anta", "A-Flash", "Test", day());
    let _ = gc.create_gear(&gear).await.unwrap();
    let body: Value = serde_json::from_str(&last_write(&server).await.body).unwrap();
    assert_eq!(body["notes"], Value::Null);
}

/// Garmin only knows the lower-case activity type keys that `get_activity_types` lists
/// (`YOGA` or `RUNNING` answer 400), so the keys are lower-cased on the way out.
#[tokio::test]
async fn gear_activity_type_keys_go_out_in_lower_case() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let mut gear = NewGear::new("shoes", "Anta", "A-Flash", "Test", day());
    gear.activity_type_keys = vec!["RUNNING".to_owned(), "Trail_Running".to_owned()];
    let _ = gc.create_gear(&gear).await.unwrap();
    let body: Value = serde_json::from_str(&last_write(&server).await.body).unwrap();
    assert_eq!(
        body["associatedActivityTypes"][0]["activityTypeKey"],
        "running"
    );
    assert_eq!(
        body["associatedActivityTypes"][1]["activityTypeKey"],
        "trail_running"
    );
}

/// A PUT with no body must not carry a `Content-Type`: Garmin answers 415 to a form type with
/// nothing to decode (confirmed against a real account).
#[tokio::test]
async fn a_write_without_a_body_sends_no_content_type() {
    let (server, gc) = served(json!({"ok": 1})).await;
    gc.set_gear_status(DASHED, GearStatus::Retired)
        .await
        .unwrap();
    let w = last_write(&server).await;
    assert_eq!(w.method, "PUT");
    assert_eq!(w.body, "");
    assert_eq!(w.content_type, None);
}
