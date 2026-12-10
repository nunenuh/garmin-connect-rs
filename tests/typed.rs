//! the `*_typed` methods: each returns the struct the original's TypeScript declares, and a
//! response that does not fit is an error that names the field
//! (garmin-connect 1.6.2), checked against the golden captures.

mod common;

use chrono::FixedOffset;
use garmin_connect::clock::Clock;
use garmin_connect::token::{OAuth1Token, OAuth2Token};
use garmin_connect::{Credentials, GarminConnect, Workout};
use serde_json::{json, Value};
use std::sync::Arc;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Frozen at 2025-12-10T00:00:00Z in UTC, like the captures.
struct Frozen;
impl Clock for Frozen {
    fn nonce(&self) -> String {
        "n".into()
    }
    fn timestamp(&self) -> u64 {
        0
    }
    fn now_ms(&self) -> i64 {
        1765324800000
    }
    fn offset_at(&self, _ms: i64) -> FixedOffset {
        FixedOffset::east_opt(0).unwrap()
    }
}

fn golden(name: &str) -> Value {
    let p = format!("{}/tests/golden/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn golden_result(name: &str) -> Value {
    golden(name)["result"].clone()
}

/// A client with tokens, and one answer for every request.
async fn serve(body: Value) -> (MockServer, GarminConnect) {
    let server = common::fake_garmin().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&server)
        .await;
    let gc = GarminConnect::builder(Credentials::new("u", "p"))
        .base_urls(
            &server.uri(),
            &server.uri(),
            "https://connect.garmin.com/modern",
        )
        .clock(Arc::new(Frozen))
        .build()
        .unwrap();
    let o1 = json!({"oauth_token": "OT1", "oauth_token_secret": "OS1"});
    let o2 = json!({"access_token": "AT1", "refresh_token": "RT1", "expires_in": 3600});
    gc.load_token(
        OAuth1Token::from_map(o1.as_object().unwrap().clone()),
        OAuth2Token::from_map(o2.as_object().unwrap().clone()),
    )
    .await;
    (server, gc)
}

/// Serve a captured response, call the typed method, and expect the same JSON back.
macro_rules! typed_matches {
    ($golden:expr, $gc:ident => $call:expr) => {{
        let body = golden_result($golden);
        let (_server, $gc) = serve(body.clone()).await;
        let got = $call.await.unwrap();
        assert_eq!(serde_json::to_value(&got).unwrap(), body, "{}", $golden);
    }};
}

#[tokio::test]
async fn reads_return_their_declared_structs() {
    typed_matches!("get_user_settings", gc => gc
        .get_user_settings_typed());
    typed_matches!("get_activities", gc => gc
        .get_activities_typed(None, None, None, None));
    typed_matches!("get_activity", gc => gc
        .get_activity_typed(123));
    typed_matches!("get_workouts", gc => gc
        .get_workouts_typed(None, None));
    typed_matches!("get_workout_detail", gc => gc
        .get_workout_detail_typed("9001"));
    typed_matches!("get_heart_rate", gc => gc
        .get_heart_rate_typed(None));
    typed_matches!("get_sleep_data", gc => gc
        .get_sleep_data_typed(None));
    typed_matches!("get_daily_weight_data", gc => gc
        .get_daily_weight_data_typed(None));
    typed_matches!("get_golf_summary", gc => gc
        .get_golf_summary_typed());
    typed_matches!("get_golf_scorecard", gc => gc
        .get_golf_scorecard_typed(1));
}

#[tokio::test]
async fn the_profile_is_a_social_profile() {
    let body = json!({"displayName": "test-display", "profileId": 42});
    let (_server, gc) = serve(body.clone()).await;
    let p = gc.get_user_profile_typed().await.unwrap();
    assert_eq!(p.profile_id.as_ref().unwrap().as_u64(), Some(42));
    assert_eq!(serde_json::to_value(&p).unwrap(), body);
}

#[tokio::test]
async fn writes_return_their_declared_structs() {
    typed_matches!("update_weight_makassar_whole", gc => gc
        .update_weight_typed(None, 176.0, "UTC"));
    typed_matches!("update_hydration_16oz", gc => gc
        .update_hydration_log_ounces_typed(None, 16.0));
    typed_matches!("add_running_workout", gc => gc
        .add_running_workout_typed("n", 5000.0, "d"));
}

#[tokio::test]
async fn add_workout_returns_the_declared_detail() {
    let body = golden_result("add_workout_detail");
    let (_server, gc) = serve(body.clone()).await;
    let detail = json!({"workoutName": "x"});
    let w = Workout::Detail(detail.as_object().unwrap().clone());
    let got = gc.add_workout_typed(&w).await.unwrap();
    assert_eq!(serde_json::to_value(&got).unwrap(), body);
}

/// A field of the wrong type is an error that names the type and the path.
#[tokio::test]
async fn a_response_that_does_not_fit_names_the_field() {
    let (_server, gc) = serve(json!({"restingHeartRate": "high"})).await;
    let err = gc.get_heart_rate_typed(None).await.unwrap_err().to_string();
    assert!(
        err.starts_with("The response is not a HeartRate: restingHeartRate: "),
        "{err}"
    );

    let (_server, gc) = serve(json!({"heartRateValueDescriptors": [{"index": "x"}]})).await;
    let err = gc.get_heart_rate_typed(None).await.unwrap_err().to_string();
    assert!(err.contains("heartRateValueDescriptors[0].index"), "{err}");
}

/// The error from the request itself is not hidden by the typing.
#[tokio::test]
async fn request_errors_pass_through() {
    let server = common::fake_garmin().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(500).set_body_json(json!({"error": "boom"})))
        .mount(&server)
        .await;
    let gc = GarminConnect::builder(Credentials::new("u", "p"))
        .base_urls(
            &server.uri(),
            &server.uri(),
            "https://connect.garmin.com/modern",
        )
        .clock(Arc::new(Frozen))
        .build()
        .unwrap();
    let o1 = json!({"oauth_token": "OT1", "oauth_token_secret": "OS1"});
    let o2 = json!({"access_token": "AT1", "refresh_token": "RT1", "expires_in": 3600});
    gc.load_token(
        OAuth1Token::from_map(o1.as_object().unwrap().clone()),
        OAuth2Token::from_map(o2.as_object().unwrap().clone()),
    )
    .await;
    let err = gc.get_heart_rate_typed(None).await.unwrap_err().to_string();
    assert_eq!(err, golden("get_heart_rate_500")["error"]);
}

/// Every typed method sends exactly the requests its `Value` method sends.
macro_rules! same_requests {
    ($gc:ident, $server:ident, $typed:expr, $plain:expr) => {{
        let before = $server.received_requests().await.unwrap().len();
        $typed.await.unwrap();
        let mid = $server.received_requests().await.unwrap().len();
        $plain.await.unwrap();
        let all = $server.received_requests().await.unwrap();
        let (first, second) = (&all[before..mid], &all[mid..]);
        assert!(
            !first.is_empty() && first.len() == second.len(),
            "{}",
            stringify!($typed)
        );
        for (a, b) in first.iter().zip(second) {
            assert_eq!(
                (a.method.as_str(), a.url.path(), a.url.query(), &a.body),
                (b.method.as_str(), b.url.path(), b.url.query(), &b.body),
                "{}",
                stringify!($typed)
            );
        }
    }};
}

#[tokio::test]
async fn typed_methods_send_the_same_requests_as_the_plain_ones() {
    // Loose answers: every typed struct has only optional fields, so any object loads;
    // a list is served for the list methods.
    let (server, gc) = serve(json!({"profileId": 1})).await;
    same_requests!(
        gc,
        server,
        gc.get_user_settings_typed(),
        gc.get_user_settings()
    );
    same_requests!(
        gc,
        server,
        gc.get_user_profile_typed(),
        gc.get_user_profile()
    );
    same_requests!(gc, server, gc.get_activity_typed(123), gc.get_activity(123));
    same_requests!(
        gc,
        server,
        gc.get_workout_detail_typed("9001"),
        gc.get_workout_detail("9001")
    );
    same_requests!(
        gc,
        server,
        gc.get_sleep_data_typed(None),
        gc.get_sleep_data(None)
    );
    same_requests!(
        gc,
        server,
        gc.get_daily_weight_data_typed(None),
        gc.get_daily_weight_data(None)
    );
    same_requests!(
        gc,
        server,
        gc.update_weight_typed(None, 150.5, "UTC"),
        gc.update_weight(None, 150.5, "UTC")
    );
    same_requests!(
        gc,
        server,
        gc.update_hydration_log_ounces_typed(None, 16.0),
        gc.update_hydration_log_ounces(None, 16.0)
    );
    same_requests!(
        gc,
        server,
        gc.get_golf_summary_typed(),
        gc.get_golf_summary()
    );
    same_requests!(
        gc,
        server,
        gc.get_golf_scorecard_typed(77),
        gc.get_golf_scorecard(77)
    );
    same_requests!(
        gc,
        server,
        gc.get_heart_rate_typed(None),
        gc.get_heart_rate(None)
    );
    same_requests!(
        gc,
        server,
        gc.add_running_workout_typed("n", 5000.0, "d"),
        gc.add_running_workout("n", 5000.0, "d")
    );
    let w = Workout::Detail(json!({"workoutName": "x"}).as_object().unwrap().clone());
    same_requests!(gc, server, gc.add_workout_typed(&w), gc.add_workout(&w));

    let (server, gc) = serve(json!([{"activityId": 1}])).await;
    same_requests!(
        gc,
        server,
        gc.get_activities_typed(Some(5), Some(7), Some("running"), None),
        gc.get_activities(Some(5), Some(7), Some("running"), None)
    );
    same_requests!(
        gc,
        server,
        gc.get_workouts_typed(Some(2), Some(9)),
        gc.get_workouts(Some(2), Some(9))
    );
}
