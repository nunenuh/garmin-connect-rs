//! Workout reads and delete from `dist/garmin/GarminConnect.js:303-190` (garmin-connect
//! 1.6.2): `getWorkouts`, `getWorkoutDetail`, `deleteWorkout`, against the golden captures.

mod common;

use garmin_connect::token::{OAuth1Token, OAuth2Token};
use garmin_connect::{Credentials, GarminConnect};
use serde_json::{json, Value};
use wiremock::matchers::path;
use wiremock::{Mock, MockServer, ResponseTemplate};

fn golden(name: &str) -> Value {
    let p = format!("{}/tests/golden/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

/// The raw query string of golden request 0 (empty when none).
fn golden_query(g: &Value) -> String {
    g["requests"][0]["url"]
        .as_str()
        .unwrap()
        .split_once('?')
        .map(|(_, q)| q.to_owned())
        .unwrap_or_default()
}

fn header_of<'a>(g: &'a Value, name: &str) -> &'a str {
    g["requests"][0]["headers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h[0].as_str().unwrap().eq_ignore_ascii_case(name))
        .unwrap()[1]
        .as_str()
        .unwrap()
}

/// A client holding tokens (no login) and the capture's workout answers.
async fn fake() -> (MockServer, GarminConnect) {
    let server = common::fake_garmin().await;
    for (p, name) in [
        ("/workout-service/workouts", "get_workouts"),
        ("/workout-service/workout/9001", "get_workout_detail"),
        (
            "/workout-service/workout/0",
            "get_workout_detail_zero_string",
        ),
    ] {
        Mock::given(path(p))
            .respond_with(ResponseTemplate::new(200).set_body_json(golden(name)["result"].clone()))
            .mount(&server)
            .await;
    }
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

async fn only_request(server: &MockServer) -> wiremock::Request {
    let mut reqs = server.received_requests().await.unwrap();
    assert_eq!(reqs.len(), 1, "exactly one request");
    reqs.remove(0)
}

#[tokio::test]
async fn get_workouts_sends_start_and_limit() {
    let (server, gc) = fake().await;
    let out = gc.get_workouts(Some(0), Some(20)).await.unwrap();
    let g = golden("get_workouts");
    assert_eq!(out, g["result"]);
    let r = only_request(&server).await;
    assert_eq!(r.url.path(), g["requests"][0]["path"]);
    assert_eq!(r.url.query().unwrap(), golden_query(&g));
}

#[tokio::test]
async fn get_workouts_leaves_out_missing_params_like_axios() {
    let (server, gc) = fake().await;
    gc.get_workouts(None, None).await.unwrap();
    let g = golden("get_workouts_no_params");
    let r = only_request(&server).await;
    assert_eq!(r.url.query().unwrap_or(""), golden_query(&g));
}

#[tokio::test]
async fn get_workout_detail_reads_one_workout() {
    let (server, gc) = fake().await;
    let out = gc.get_workout_detail("9001").await.unwrap();
    let g = golden("get_workout_detail");
    assert_eq!(out, g["result"]);
    assert_eq!(
        only_request(&server).await.url.path(),
        g["requests"][0]["path"]
    );
}

/// The id is a string, so `"0"` is truthy in the original and goes through.
#[tokio::test]
async fn the_string_zero_is_a_valid_workout_id() {
    let (server, gc) = fake().await;
    gc.get_workout_detail("0").await.unwrap();
    let g = golden("get_workout_detail_zero_string");
    assert_eq!(
        only_request(&server).await.url.path(),
        g["requests"][0]["path"]
    );
}

#[tokio::test]
async fn delete_workout_is_the_captured_post_with_the_override() {
    let (server, gc) = fake().await;
    gc.delete_workout("9001").await.unwrap();
    let g = golden("delete_workout");
    let r = only_request(&server).await;
    assert_eq!(r.method.as_str(), g["requests"][0]["method"]);
    assert_eq!(r.url.path(), g["requests"][0]["path"]);
    assert_eq!(r.headers.get("x-http-method-override").unwrap(), "DELETE");
    assert_eq!(
        r.headers.get("content-type").unwrap(),
        header_of(&g, "content-type")
    );
    assert_eq!(r.body, Vec::<u8>::new());
}

/// Empty ids give the original's two different texts and send nothing.
#[tokio::test]
async fn empty_ids_are_rejected_before_any_request() {
    let (server, gc) = fake().await;
    assert_eq!(
        gc.get_workout_detail("").await.unwrap_err().to_string(),
        golden("get_workout_detail_missing")["error"]
    );
    assert_eq!(
        gc.delete_workout("").await.unwrap_err().to_string(),
        golden("delete_workout_missing")["error"]
    );
    assert!(server.received_requests().await.unwrap().is_empty());
}
