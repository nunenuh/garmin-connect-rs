//! A wrapped error (`Error in <method>: ...`) keeps the error behind it as its source, so a
//! caller can still tell a rate limit or an HTTP failure from a bad argument. The text is the
//! same as before. Fake server only.

mod common;

use garmin_connect::token::{OAuth1Token, OAuth2Token};
use garmin_connect::{Credentials, Error, GarminConnect};
use serde_json::json;
use std::error::Error as _;
use std::sync::Arc;
use wiremock::matchers::any;
use wiremock::{Mock, ResponseTemplate};

async fn client(status: u16, retry_after: Option<&str>) -> (wiremock::MockServer, GarminConnect) {
    let server = common::fake_garmin().await;
    let mut template = ResponseTemplate::new(status).set_body_json(json!({"error": "boom"}));
    if let Some(v) = retry_after {
        template = template.insert_header("Retry-After", v);
    }
    Mock::given(any())
        .respond_with(template)
        .mount(&server)
        .await;
    let gc = GarminConnect::builder(Credentials::new("u", "p"))
        .base_urls(
            &server.uri(),
            &server.uri(),
            "https://connect.garmin.com/modern",
        )
        .clock(Arc::new(common::Frozen))
        .rate_limit_retries(0)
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

fn behind(err: &Error) -> &Error {
    // both ways to reach it agree
    let std_source = err.source().expect("a wrapped error has a source");
    assert_eq!(std_source.to_string(), err.cause().unwrap().to_string());
    err.cause().expect("a wrapped error has a cause")
}

#[tokio::test]
async fn a_rate_limit_stays_visible_through_an_extension_and_a_ported_method() {
    let (_server, gc) = client(429, Some("7")).await;
    for err in [
        gc.get_hrv_data(None).await.unwrap_err(),
        gc.get_heart_rate(None).await.unwrap_err(),
        gc.get_course_favorites().await.unwrap_err(),
    ] {
        assert!(err.to_string().starts_with("Error in "), "{err}");
        assert!(
            matches!(
                behind(&err),
                Error::RateLimited {
                    status: 429,
                    retry_after_secs: Some(7)
                }
            ),
            "{err:?}"
        );
    }
}

#[tokio::test]
async fn an_http_failure_is_the_source_and_its_text_is_the_message() {
    let (_server, gc) = client(500, None).await;
    let err = gc.get_hrv_data(None).await.unwrap_err();
    let inner = behind(&err);
    assert!(matches!(inner, Error::Http(_)), "{inner:?}");
    assert_eq!(err.to_string(), format!("Error in getHrvData: {inner}"));
}

#[tokio::test]
async fn a_bad_argument_has_no_source() {
    let (server, gc) = client(200, None).await;
    let err = gc.convert_activity_to_course(0).await.unwrap_err();
    assert!(err.source().is_none() && err.cause().is_none(), "{err:?}");
    assert!(Error::MissingActivityId.cause().is_none());
    assert_eq!(
        err.to_string(),
        "Error in convertActivityToCourse: Missing activityId"
    );
    assert!(server.received_requests().await.unwrap().is_empty());
}
