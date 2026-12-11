//! Goal and zone writes (extensions): a daily wellness goal, the step goal, and heart rate and
//! power zones. **Fake server only**: the shapes come from python-garminconnect
//! (`docs/endpoints.md`); nothing was sent to Garmin. The step goal and the zones are replaced as
//! whole objects, so the step goal is read first (that read was confirmed against a real account).

mod common;

use common::{client_for, day9, fake_garmin, served, served_empty, served_status};
use garmin_connect::GarminConnect;
use serde_json::{json, Value};
use wiremock::matchers::{any, method};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn with_goal(reads: Value) -> (MockServer, GarminConnect) {
    let server = fake_garmin().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(reads))
        .mount(&server)
        .await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": 1})))
        .mount(&server)
        .await;
    let gc = client_for(&server).await;
    (server, gc)
}

async fn seen(server: &MockServer) -> Vec<(String, String, String)> {
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| {
            (
                r.method.to_string(),
                r.url.path().to_owned(),
                String::from_utf8(r.body.clone()).unwrap(),
            )
        })
        .collect()
}

#[cfg(feature = "unverified-writes")]
#[tokio::test]
async fn a_daily_goal_is_put_under_its_dashed_name() {
    let (server, gc) = served(json!({"ok": 1})).await;
    wrote!(
        server,
        gc.set_daily_goal("floors_climbed", 12.0, day9()),
        "PUT",
        "/goal-service/goal/user/effective/floors-climbed/2025-12-09",
        None,
        r#"{"goalValue":12,"goalType":"FLOORS_CLIMBED"}"#
    );
    wrote!(
        server,
        gc.set_daily_goal("INTENSITY_MINUTES", 150.5, None),
        "PUT",
        "/goal-service/goal/user/effective/intensity-minutes/2025-12-10",
        None,
        r#"{"goalValue":150.5,"goalType":"INTENSITY_MINUTES"}"#
    );
    // the weight goal keeps its upper-case name in the path
    wrote!(
        server,
        gc.set_daily_goal("weight_grams", 70000.0, day9()),
        "PUT",
        "/goal-service/goal/user/effective/WEIGHT_GRAMS/2025-12-09",
        None,
        r#"{"goalValue":70000,"goalType":"WEIGHT_GRAMS"}"#
    );
}

#[tokio::test]
async fn the_step_goal_is_read_changed_and_put_back() {
    let current = json!({"goalType": "STEPS", "userGoal": 0, "deviceGoal": 9000, "userGoalCategory": "my-auto", "effective": true});
    let (server, gc) = with_goal(current).await;
    gc.set_steps_goal(Some(12000), day9()).await.unwrap();
    let path = "/wellness-service/wellness/wellness-goals/consolidated/steps/2025-12-09";
    assert_eq!(
        seen(&server).await,
        vec![
            ("GET".to_owned(), path.to_owned(), String::new()),
            (
                "PUT".to_owned(),
                path.to_owned(),
                r#"{"goalType":"STEPS","userGoal":12000,"deviceGoal":9000,"userGoalCategory":"manual","effective":true}"#.to_owned()
            ),
        ]
    );
    // one step is still a manual goal
    let (server, gc) = with_goal(json!({"goalType": "STEPS"})).await;
    gc.set_steps_goal(Some(1), day9()).await.unwrap();
    assert_eq!(
        seen(&server).await[1].2,
        r#"{"goalType":"STEPS","userGoal":1,"userGoalCategory":"manual"}"#
    );
    // None and 0 go back to the automatic goal
    for steps in [None, Some(0)] {
        let (server, gc) =
            with_goal(json!({"goalType": "STEPS", "userGoal": 5000, "userGoalCategory": "manual"}))
                .await;
        gc.set_steps_goal(steps, day9()).await.unwrap();
        assert_eq!(
            seen(&server).await[1].2,
            r#"{"goalType":"STEPS","userGoal":0,"userGoalCategory":"my-auto"}"#
        );
    }
    // an answer that is not an object starts from a bare goal
    let (server, gc) = with_goal(json!("")).await;
    gc.set_steps_goal(Some(8000), None).await.unwrap();
    let all = seen(&server).await;
    assert_eq!(
        all[0].1,
        "/wellness-service/wellness/wellness-goals/consolidated/steps/2025-12-10"
    );
    assert_eq!(
        all[1].2,
        r#"{"goalType":"STEPS","userGoal":8000,"userGoalCategory":"manual"}"#
    );
}

#[tokio::test]
async fn zones_are_put_as_given() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let hr = vec![json!({"sport": "DEFAULT", "trainingMethod": "HR_MAX", "zone1Floor": 100})];
    wrote!(
        server,
        gc.update_heart_rate_zones(&hr),
        "PUT",
        "/biometric-service/heartRateZones/",
        None,
        r#"[{"sport":"DEFAULT","trainingMethod":"HR_MAX","zone1Floor":100}]"#
    );
    let power = vec![
        json!({"sport": "CYCLING", "functionalThresholdPower": 250}),
        json!({"sport": "RUNNING"}),
    ];
    wrote!(
        server,
        gc.update_power_zones(&power),
        "PUT",
        "/biometric-service/powerZones/all",
        None,
        r#"[{"sport":"CYCLING","functionalThresholdPower":250},{"sport":"RUNNING"}]"#
    );
}

#[tokio::test]
async fn bad_arguments_are_rejected_before_any_request() {
    let (server, gc) = served(json!({"ok": 1})).await;
    let cases = vec![
        #[cfg(feature = "unverified-writes")]
        (
            "setDailyGoal",
            gc.set_daily_goal("", 1.0, None).await.unwrap_err(),
        ),
        #[cfg(feature = "unverified-writes")]
        (
            "setDailyGoal",
            gc.set_daily_goal("floors climbed", 1.0, None)
                .await
                .unwrap_err(),
        ),
        #[cfg(feature = "unverified-writes")]
        (
            "setDailyGoal",
            gc.set_daily_goal("../x", 1.0, None).await.unwrap_err(),
        ),
        #[cfg(feature = "unverified-writes")]
        (
            "setDailyGoal",
            gc.set_daily_goal("HYDRATION", 0.0, None).await.unwrap_err(),
        ),
        #[cfg(feature = "unverified-writes")]
        (
            "setDailyGoal",
            gc.set_daily_goal("HYDRATION", -1.0, None)
                .await
                .unwrap_err(),
        ),
        #[cfg(feature = "unverified-writes")]
        (
            "setDailyGoal",
            gc.set_daily_goal("HYDRATION", f64::NAN, None)
                .await
                .unwrap_err(),
        ),
        #[cfg(feature = "unverified-writes")]
        (
            "setDailyGoal",
            gc.set_daily_goal("HYDRATION", f64::INFINITY, None)
                .await
                .unwrap_err(),
        ),
        (
            "updateHeartRateZones",
            gc.update_heart_rate_zones(&[]).await.unwrap_err(),
        ),
        (
            "updateHeartRateZones",
            gc.update_heart_rate_zones(&[json!(1)]).await.unwrap_err(),
        ),
        (
            "updatePowerZones",
            gc.update_power_zones(&[]).await.unwrap_err(),
        ),
        (
            "updatePowerZones",
            gc.update_power_zones(&[json!({"a": 1}), json!([1])])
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
        gc.update_power_zones(&[]).await.unwrap_err().to_string(),
        "Error in updatePowerZones: zones must be a non-empty list of zone objects"
    );
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "a bad argument sent a request"
    );
}

#[tokio::test]
async fn errors_name_the_method_and_an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    #[cfg(feature = "unverified-writes")]
    assert_eq!(
        gc.set_daily_goal("HYDRATION", 2000.0, None)
            .await
            .unwrap_err()
            .to_string(),
        "Error in setDailyGoal: ERROR: (500), Internal Server Error, {\"error\":\"boom\"}"
    );
    for (name, err) in [
        (
            "setStepsGoal",
            gc.set_steps_goal(Some(1), None).await.unwrap_err(),
        ),
        (
            "updateHeartRateZones",
            gc.update_heart_rate_zones(&[json!({"a": 1})])
                .await
                .unwrap_err(),
        ),
        (
            "updatePowerZones",
            gc.update_power_zones(&[json!({"a": 1})]).await.unwrap_err(),
        ),
    ] {
        assert!(
            err.to_string().starts_with(&format!("Error in {name}: ")),
            "{err}"
        );
    }
    let (_server, gc) = served_empty().await;
    assert_eq!(
        gc.update_power_zones(&[json!({"a": 1})]).await.unwrap(),
        json!("")
    );
}
