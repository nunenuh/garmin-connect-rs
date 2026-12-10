//! `addWorkout`, `addRunningWorkout` and the `Running` template from
//! `dist/garmin/GarminConnect.js:324-365` and `dist/garmin/workouts` (garmin-connect 1.6.2).
//! Every request body is compared with the capture as text, byte for byte.

mod common;

use garmin_connect::token::{OAuth1Token, OAuth2Token};
use garmin_connect::{Credentials, GarminConnect, Running, Workout};
use serde_json::{json, Map, Value};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn golden(name: &str) -> Value {
    let p = format!("{}/tests/golden/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

async fn fake() -> (MockServer, GarminConnect) {
    let server = common::fake_garmin().await;
    Mock::given(method("POST"))
        .and(path("/workout-service/workout"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"workoutId": 9003, "workoutName": "created"})),
        )
        .mount(&server)
        .await;
    let gc = GarminConnect::builder(Credentials::new("u", "p"))
        .base_urls(
            &server.uri(),
            &server.uri(),
            "https://connect.garmin.com/modern",
        )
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

/// The one request, as (path, content-type, body text), compared with the capture.
async fn assert_sent_like(server: &MockServer, scenario: &str) {
    let g = golden(scenario);
    let reqs = server.received_requests().await.unwrap();
    assert_eq!(reqs.len(), 1, "{scenario}: one request");
    assert_eq!(reqs[0].method.as_str(), g["requests"][0]["method"]);
    assert_eq!(reqs[0].url.path(), g["requests"][0]["path"]);
    assert_eq!(
        reqs[0].headers.get("content-type").unwrap(),
        "application/json"
    );
    assert_eq!(
        String::from_utf8(reqs[0].body.clone()).unwrap(),
        g["requests"][0]["body_utf8"].as_str().unwrap(),
        "{scenario}: body"
    );
}

fn detail() -> Map<String, Value> {
    let v = json!({
        "workoutId": 5, "ownerId": 6, "updatedDate": "2026-01-01", "createdDate": "2026-01-01",
        "author": {"userProfilePk": 1}, "workoutName": "Hills",
        "sportType": {"sportTypeId": 1, "sportTypeKey": "running"},
        // 3.0 is the JavaScript number 3: it must be written as `3`.
        "workoutSegments": [{"workoutSteps": [{"endConditionValue": 3.0, "targetValueOne": 1.5, "workoutId": 8}]}],
        "description": ""
    });
    v.as_object().unwrap().clone()
}

#[tokio::test]
async fn add_running_workout_posts_the_template_with_the_rounded_distance() {
    let (server, gc) = fake().await;
    let out = gc
        .add_running_workout("Easy 10k", 10000.4, "Steady")
        .await
        .unwrap();
    assert_eq!(out, golden("add_running_workout")["result"]);
    assert_sent_like(&server, "add_running_workout").await;
}

#[tokio::test]
async fn an_empty_description_gets_the_default_text_in_the_same_place() {
    let (server, gc) = fake().await;
    gc.add_running_workout("Tempo", 42195.5, "").await.unwrap();
    assert_sent_like(&server, "add_running_workout_default_description").await;
}

/// `Math.round` sends ties toward +Infinity: -2.5 becomes -2 (Rust's `round` gives -3).
#[tokio::test]
async fn distance_ties_round_toward_positive_infinity_like_math_round() {
    let (server, gc) = fake().await;
    gc.add_running_workout("Back", -2.5, "x").await.unwrap();
    assert_sent_like(&server, "add_running_workout_negative_tie").await;
}

/// An invalid Running (distance 0) is not rejected by the original: it goes through the
/// generic path and posts the instance's own keys (`data`) plus the default description.
#[tokio::test]
async fn an_invalid_running_posts_its_data_key_like_the_original() {
    let (server, gc) = fake().await;
    gc.add_running_workout("Zero", 0.0, "none").await.unwrap();
    assert_sent_like(&server, "add_running_workout_zero_distance").await;
}

#[tokio::test]
async fn a_running_with_a_workout_id_keeps_it_in_the_template_order() {
    let (server, gc) = fake().await;
    let mut r = Running::new();
    r.set_name("With id");
    r.set_distance(5000.0);
    r.set_workout_id(77);
    gc.add_workout(&Workout::Running(r)).await.unwrap();
    assert_sent_like(&server, "add_workout_running_with_id").await;
}

#[tokio::test]
async fn a_detail_loses_its_five_server_keys_and_gets_the_default_description() {
    let (server, gc) = fake().await;
    gc.add_workout(&Workout::Detail(detail())).await.unwrap();
    assert_sent_like(&server, "add_workout_detail").await;
}

#[tokio::test]
async fn a_missing_description_is_added_at_the_end() {
    let (server, gc) = fake().await;
    let mut d = detail();
    d.remove("description");
    gc.add_workout(&Workout::Detail(d)).await.unwrap();
    assert_sent_like(&server, "add_workout_detail_no_description").await;
}

#[tokio::test]
async fn a_null_description_is_replaced_in_place() {
    let (server, gc) = fake().await;
    let mut d = detail();
    d.insert("description".into(), Value::Null);
    gc.add_workout(&Workout::Detail(d)).await.unwrap();
    assert_sent_like(&server, "add_workout_detail_null_description").await;
}

#[tokio::test]
async fn a_given_description_is_kept() {
    let (server, gc) = fake().await;
    let mut d = detail();
    d.insert("description".into(), json!("mine"));
    gc.add_workout(&Workout::Detail(d)).await.unwrap();
    assert_sent_like(&server, "add_workout_detail_kept_description").await;
}

#[tokio::test]
async fn a_description_that_comes_first_stays_first() {
    let (server, gc) = fake().await;
    let v = json!({"description": "", "workoutName": "First", "workoutId": 1});
    gc.add_workout(&Workout::Detail(v.as_object().unwrap().clone()))
        .await
        .unwrap();
    assert_sent_like(&server, "add_workout_detail_description_first").await;
}

#[test]
fn running_reads_back_like_the_original_getters() {
    let mut r = Running::new();
    assert!(!r.is_valid());
    assert_eq!(r.distance(), 0.0);
    r.set_name("Long");
    assert!(!r.is_valid(), "no distance yet");
    r.set_distance(1500.5);
    assert_eq!(r.distance(), 1501.0);
    assert!(r.is_valid());
    assert_eq!(r.to_string(), "Long, 1.50km");
    r.set_distance(f64::NAN);
    assert!(!r.is_valid());
}
