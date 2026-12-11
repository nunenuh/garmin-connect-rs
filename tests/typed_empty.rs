//! Before a day has data Garmin answers 200 with an empty body. A `Value` read returns the empty
//! string; the `*_typed` form of the same read is `Error::Typed`, because "" is not a struct.
//! The guide says so ("Typed responses"); this pins it.

mod common;

use common::{client_for, fake_garmin};
use garmin_connect::Error;
use serde_json::Value;
use wiremock::matchers::any;
use wiremock::{Mock, ResponseTemplate};

#[tokio::test]
async fn an_empty_answer_is_an_empty_string_untyped_and_a_typed_error_typed() {
    let server = fake_garmin().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    let gc = client_for(&server).await;

    assert_eq!(
        gc.get_hrv_data(None).await.unwrap(),
        Value::String(String::new())
    );
    match gc.get_hrv_data_typed(None).await.unwrap_err() {
        Error::Typed { ty, .. } => assert_eq!(ty, "HrvData"),
        other => panic!("expected Error::Typed, got {other}"),
    }
}
