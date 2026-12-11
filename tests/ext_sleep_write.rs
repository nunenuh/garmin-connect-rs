//! Sleep writes (extensions): notes, naps and a night's window. **Fake server only**: the shapes
//! come from python-garminconnect (`docs/endpoints.md`); nothing was sent to Garmin. Times are
//! instants plus an IANA time zone, which must be the profile's: Garmin files a night under the
//! day you woke up and a nap under its day in that zone, and the day is worked out from the end.

mod common;

use chrono::{DateTime, Utc};
use common::{client_for, day9, fake_garmin, served_empty, served_status};
use garmin_connect::GarminConnect;
use serde_json::{json, Value};
use wiremock::matchers::{any, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn t(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}

/// A server whose profile has a profile id, whose GETs answer `reads`, and whose other
/// requests answer `{"ok": 1}`.
async fn with_profile(reads: Value) -> (MockServer, GarminConnect) {
    let server = fake_garmin().await;
    Mock::given(path("/userprofile-service/socialProfile"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "displayName": "test-display", "profileId": 4242
        })))
        .mount(&server)
        .await;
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

/// The requests the server saw, without the profile read: (verb, path and query, body).
async fn seen(server: &MockServer) -> Vec<(String, String, String)> {
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| r.url.path() != "/userprofile-service/socialProfile")
        .map(|r| {
            let target = match r.url.query() {
                Some(q) => format!("{}?{q}", r.url.path()),
                None => r.url.path().to_owned(),
            };
            (
                r.method.to_string(),
                target,
                String::from_utf8(r.body.clone()).unwrap(),
            )
        })
        .collect()
}

#[tokio::test]
async fn notes_are_put_and_deleted() {
    let (server, gc) = with_profile(json!({"ok": 1})).await;
    wrote!(
        server,
        gc.set_sleep_note(day9().unwrap(), "slept badly"),
        "PUT",
        "/sleep-service/sleep/dailySleep/2025-12-09/note",
        None,
        r#"{"userNote":"slept badly"}"#
    );
    wrote!(
        server,
        gc.set_sleep_note(day9().unwrap(), ""),
        "PUT",
        "/sleep-service/sleep/dailySleep/2025-12-09/note",
        None,
        r#"{"userNote":""}"#
    );
    wrote!(
        server,
        gc.delete_sleep_note(day9().unwrap()),
        "DELETE",
        "/sleep-service/sleep/dailySleep/2025-12-09/note",
        None,
        ""
    );
}

#[tokio::test]
async fn a_nap_is_posted_with_its_offsets_and_the_profile_id() {
    let (server, gc) = with_profile(json!({"ok": 1})).await;
    wrote!(
        server,
        gc.add_nap(
            t("2025-12-09T13:00:00Z"),
            t("2025-12-09T14:00:00Z"),
            "Europe/Paris"
        ),
        "POST",
        "/sleep-service/sleep/nap",
        None,
        concat!(
            r#"{"calendarDate":"2025-12-09","userProfilePK":4242,"napTimeSec":3600,"#,
            r#""napStartTimestampGMT":"2025-12-09T13:00:00.0","napEndTimestampGMT":"2025-12-09T14:00:00.0","#,
            r#""napStartTimeOffset":60,"napEndTimeOffset":60,"napSource":2}"#
        )
    );
    // the day is the end's day in the zone, and each offset is the zone's at that instant
    wrote!(
        server,
        gc.add_nap(
            t("2025-12-09T12:30:00Z"),
            t("2025-12-09T13:30:00Z"),
            "Australia/Sydney"
        ),
        "POST",
        "/sleep-service/sleep/nap",
        None,
        concat!(
            r#"{"calendarDate":"2025-12-10","userProfilePK":4242,"napTimeSec":3600,"#,
            r#""napStartTimestampGMT":"2025-12-09T12:30:00.0","napEndTimestampGMT":"2025-12-09T13:30:00.0","#,
            r#""napStartTimeOffset":660,"napEndTimeOffset":660,"napSource":2}"#
        )
    );
    // a nap across a clock change: each offset is the zone's at its own instant
    wrote!(
        server,
        gc.add_nap(
            t("2026-03-29T00:30:00Z"),
            t("2026-03-29T01:30:00Z"),
            "Europe/Paris"
        ),
        "POST",
        "/sleep-service/sleep/nap",
        None,
        concat!(
            r#"{"calendarDate":"2026-03-29","userProfilePK":4242,"napTimeSec":3600,"#,
            r#""napStartTimestampGMT":"2026-03-29T00:30:00.0","napEndTimestampGMT":"2026-03-29T01:30:00.0","#,
            r#""napStartTimeOffset":60,"napEndTimeOffset":120,"napSource":2}"#
        )
    );
    // 5 minutes and 3 hours are both allowed
    gc.add_nap(t("2025-12-09T13:00:00Z"), t("2025-12-09T13:05:00Z"), "UTC")
        .await
        .unwrap();
    gc.add_nap(t("2025-12-09T13:00:00Z"), t("2025-12-09T16:00:00Z"), "UTC")
        .await
        .unwrap();
}

#[tokio::test]
async fn a_nap_is_deleted_by_its_start() {
    let (server, gc) = with_profile(json!({"ok": 1})).await;
    let start = t("2025-12-09T13:00:00Z");
    wrote!(
        server,
        gc.delete_nap(day9().unwrap(), start, "UTC"),
        "DELETE",
        format!(
            "/sleep-service/sleep/nap/2025-12-09/{}",
            start.timestamp_millis()
        ),
        None,
        ""
    );
}

#[tokio::test]
async fn a_nap_is_moved_by_its_old_start_and_end() {
    let naps = json!([
        {"napStartTimestampGMT": "2025-12-09T08:00:00.0", "napEndTimestampGMT": "2025-12-09T08:20:00.0"},
        {"napStartTimestampGMT": "2025-12-09T13:00:00.0", "napEndTimestampGMT": "2025-12-09T14:00:00.0", "deviceId": 77}
    ]);
    let (server, gc) = with_profile(naps).await;
    let old_start = t("2025-12-09T13:00:00Z").timestamp_millis();
    let old_end = t("2025-12-09T14:00:00Z").timestamp_millis();
    gc.set_nap_window(
        day9().unwrap(),
        t("2025-12-09T13:00:00Z"),
        t("2025-12-09T13:15:00Z"),
        t("2025-12-09T14:15:00Z"),
        "UTC",
    )
    .await
    .unwrap();
    assert_eq!(
        seen(&server).await,
        vec![
            (
                "GET".to_owned(),
                "/sleep-service/sleep/naps/2025-12-09?includeOverlaps=true".to_owned(),
                String::new()
            ),
            (
                "PUT".to_owned(),
                format!("/sleep-service/sleep/nap/2025-12-09/{old_start}/{old_end}"),
                concat!(
                    r#"{"calendarDate":"2025-12-09","userProfilePK":4242,"napTimeSec":3600,"#,
                    r#""napStartTimestampGMT":"2025-12-09T13:15:00.0","napEndTimestampGMT":"2025-12-09T14:15:00.0","#,
                    r#""napStartTimeOffset":0,"napEndTimeOffset":0,"napSource":2,"deviceId":77}"#
                )
                .to_owned()
            ),
        ]
    );

    // a device that is null is not sent
    let (server, gc) = with_profile(json!([
        {"napStartTimestampGMT": "2025-12-09T13:00:00.0", "napEndTimestampGMT": "2025-12-09T14:00:00.0", "deviceId": null}
    ]))
    .await;
    gc.set_nap_window(
        day9().unwrap(),
        t("2025-12-09T13:00:00Z"),
        t("2025-12-09T13:15:00Z"),
        t("2025-12-09T14:15:00Z"),
        "UTC",
    )
    .await
    .unwrap();
    assert!(!seen(&server).await[1].2.contains("deviceId"));

    // a nap that is not there sends no change; one without an end cannot be moved
    let (server, gc) = with_profile(json!([])).await;
    let err = gc
        .set_nap_window(
            day9().unwrap(),
            t("2025-12-09T13:00:00Z"),
            t("2025-12-09T13:15:00Z"),
            t("2025-12-09T14:15:00Z"),
            "UTC",
        )
        .await
        .unwrap_err();
    assert_eq!(
        err.to_string(),
        "Error in setNapWindow: no nap on 2025-12-09 starts at 2025-12-09T13:00:00+00:00"
    );
    assert_eq!(seen(&server).await.len(), 1);
    let (_server, gc) =
        with_profile(json!([{"napStartTimestampGMT": "2025-12-09T13:00:00.0"}])).await;
    let err = gc
        .set_nap_window(
            day9().unwrap(),
            t("2025-12-09T13:00:00Z"),
            t("2025-12-09T13:15:00Z"),
            t("2025-12-09T14:15:00Z"),
            "UTC",
        )
        .await
        .unwrap_err();
    assert_eq!(
        err.to_string(),
        "Error in setNapWindow: the nap on 2025-12-09 has no end time in Garmin's answer"
    );
}

fn current_night() -> Value {
    json!({
        "id": 1_765_233_000_000_u64, "calendarDate": "2025-12-09",
        "sleepStartTimestampGMT": 1, "sleepEndTimestampGMT": 2,
        "sleepStartTimestampLocal": 3, "sleepEndTimestampLocal": 4, "userNote": "n"
    })
}

#[cfg(feature = "unverified-writes")]
#[tokio::test]
async fn a_night_is_read_changed_and_sent_back_whole() {
    let (server, gc) = with_profile(current_night()).await;
    let (start, end) = (t("2025-12-08T22:30:00Z"), t("2025-12-09T06:30:00Z"));
    let got = gc
        .set_sleep_window(start, end, "Europe/Paris")
        .await
        .unwrap();
    assert_eq!(got, current_night(), "the answer is the night read again");
    let (s, e) = (start.timestamp_millis(), end.timestamp_millis());
    assert_eq!(
        seen(&server).await,
        vec![
            (
                "GET".to_owned(),
                "/sleep-service/sleep/dailySleep?date=2025-12-09".to_owned(),
                String::new()
            ),
            (
                "PUT".to_owned(),
                "/sleep-service/sleep/dailySleep/1765233000000".to_owned(),
                format!(
                    r#"{{"id":1765233000000,"calendarDate":"2025-12-09","sleepStartTimestampGMT":{s},"sleepEndTimestampGMT":{e},"sleepStartTimestampLocal":{},"sleepEndTimestampLocal":{},"userNote":"n"}}"#,
                    s + 3_600_000,
                    e + 3_600_000
                )
            ),
            (
                "GET".to_owned(),
                "/sleep-service/sleep/dailySleep?date=2025-12-09".to_owned(),
                String::new()
            ),
        ]
    );
}

#[cfg(feature = "unverified-writes")]
#[tokio::test]
async fn a_day_without_a_night_cannot_be_changed() {
    for reads in [json!({}), json!({"id": null}), json!({"id": 0}), json!("")] {
        let (server, gc) = with_profile(reads).await;
        let err = gc
            .set_sleep_window(t("2025-12-08T22:30:00Z"), t("2025-12-09T06:30:00Z"), "UTC")
            .await
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "Error in setSleepWindow: no sleep record found for 2025-12-09; use create_sleep_window()"
        );
        assert_eq!(seen(&server).await.len(), 1, "only the read was sent");
    }
}

#[cfg(feature = "unverified-writes")]
#[tokio::test]
async fn a_night_is_created_only_on_a_day_without_one() {
    let (server, gc) = with_profile(json!({"id": null, "calendarDate": "2025-12-09"})).await;
    let (start, end) = (t("2025-12-08T22:30:00Z"), t("2025-12-09T06:30:00Z"));
    gc.create_sleep_window(start, end, "Europe/Paris")
        .await
        .unwrap();
    let (s, e) = (start.timestamp_millis(), end.timestamp_millis());
    assert_eq!(
        seen(&server).await,
        vec![
            (
                "GET".to_owned(),
                "/sleep-service/sleep/dailySleep?date=2025-12-09".to_owned(),
                String::new()
            ),
            (
                "POST".to_owned(),
                "/sleep-service/sleep/dailySleep".to_owned(),
                format!(
                    r#"{{"calendarDate":"2025-12-09","sleepStartTimestampGMT":{s},"sleepEndTimestampGMT":{e},"sleepTimeSeconds":28800,"napTimeSeconds":0,"sleepWindowConfirmed":true,"userProfilePK":4242,"sleepWindowConfirmationType":"manually_confirmed"}}"#
                )
            ),
            (
                "GET".to_owned(),
                "/sleep-service/sleep/dailySleep?date=2025-12-09".to_owned(),
                String::new()
            ),
        ]
    );

    let (server, gc) = with_profile(current_night()).await;
    let err = gc.create_sleep_window(start, end, "UTC").await.unwrap_err();
    assert_eq!(
        err.to_string(),
        "Error in createSleepWindow: 2025-12-09 already has sleep; use set_sleep_window() to change it"
    );
    assert_eq!(seen(&server).await.len(), 1);

    // an id of zero or null is no night
    for reads in [json!({"id": 0}), json!({})] {
        let (server, gc) = with_profile(reads).await;
        gc.create_sleep_window(start, end, "UTC").await.unwrap();
        assert_eq!(seen(&server).await.len(), 3);
    }

    // an answer that is not a record could hide a night the POST would replace: nothing is sent
    let (server, gc) = with_profile(json!("")).await;
    let err = gc.create_sleep_window(start, end, "UTC").await.unwrap_err();
    assert_eq!(
        err.to_string(),
        "Error in createSleepWindow: Unexpected answer reading the sleep of 2025-12-09; nothing was sent"
    );
    assert_eq!(seen(&server).await.len(), 1);
}

#[tokio::test]
async fn bad_arguments_are_rejected_before_any_request() {
    let (server, gc) = with_profile(current_night()).await;
    let (a, b) = (t("2025-12-09T13:00:00Z"), t("2025-12-09T14:00:00Z"));
    let frac: DateTime<Utc> = "2025-12-09T13:00:00.5Z".parse().unwrap();
    let cases = vec![
        ("addNap", gc.add_nap(b, a, "UTC").await.unwrap_err()),
        ("addNap", gc.add_nap(a, a, "UTC").await.unwrap_err()),
        (
            "addNap",
            gc.add_nap(a, t("2025-12-09T13:04:59Z"), "UTC")
                .await
                .unwrap_err(),
        ),
        (
            "addNap",
            gc.add_nap(a, t("2025-12-09T16:00:01Z"), "UTC")
                .await
                .unwrap_err(),
        ),
        ("addNap", gc.add_nap(frac, b, "UTC").await.unwrap_err()),
        (
            "addNap",
            gc.add_nap(a, frac + chrono::Duration::hours(1), "UTC")
                .await
                .unwrap_err(),
        ),
        (
            "addNap",
            gc.add_nap(a, b, "Nowhere/Land").await.unwrap_err(),
        ),
        (
            "deleteNap",
            gc.delete_nap(day9().unwrap(), frac, "UTC")
                .await
                .unwrap_err(),
        ),
        (
            "setNapWindow",
            gc.set_nap_window(day9().unwrap(), a, b, a, "UTC")
                .await
                .unwrap_err(),
        ),
        #[cfg(feature = "unverified-writes")]
        (
            "setSleepWindow",
            gc.set_sleep_window(b, a, "UTC").await.unwrap_err(),
        ),
        #[cfg(feature = "unverified-writes")]
        (
            "setSleepWindow",
            gc.set_sleep_window(a, a, "UTC").await.unwrap_err(),
        ),
        #[cfg(feature = "unverified-writes")]
        (
            "setSleepWindow",
            gc.set_sleep_window(a, t("2025-12-10T13:00:00Z"), "UTC")
                .await
                .unwrap_err(),
        ),
        #[cfg(feature = "unverified-writes")]
        (
            "setSleepWindow",
            gc.set_sleep_window(a, b, "Nowhere/Land").await.unwrap_err(),
        ),
        #[cfg(feature = "unverified-writes")]
        (
            "createSleepWindow",
            gc.create_sleep_window(b, a, "UTC").await.unwrap_err(),
        ),
        #[cfg(feature = "unverified-writes")]
        (
            "createSleepWindow",
            gc.create_sleep_window(a, t("2025-12-10T13:00:01Z"), "UTC")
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
        gc.add_nap(a, t("2025-12-09T13:04:59Z"), "UTC")
            .await
            .unwrap_err()
            .to_string(),
        "Error in addNap: a nap must last from 5 minutes to 3 hours"
    );
    #[cfg(feature = "unverified-writes")]
    assert_eq!(
        gc.set_sleep_window(a, t("2025-12-10T13:00:00Z"), "UTC")
            .await
            .unwrap_err()
            .to_string(),
        "Error in setSleepWindow: a sleep window must be shorter than 24 hours"
    );
    assert!(
        seen(&server).await.is_empty(),
        "a bad argument sent a request"
    );
    #[cfg(feature = "unverified-writes")]
    {
        // 23 hours 59 minutes is a night
        gc.set_sleep_window(a, t("2025-12-10T12:59:00Z"), "UTC")
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn errors_name_the_method_and_an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    assert_eq!(
        gc.delete_sleep_note(day9().unwrap())
            .await
            .unwrap_err()
            .to_string(),
        "Error in deleteSleepNote: ERROR: (500), Internal Server Error, {\"error\":\"boom\"}"
    );
    for (name, err) in [
        (
            "setSleepNote",
            gc.set_sleep_note(day9().unwrap(), "x").await.unwrap_err(),
        ),
        (
            "deleteNap",
            gc.delete_nap(day9().unwrap(), t("2025-12-09T13:00:00Z"), "UTC")
                .await
                .unwrap_err(),
        ),
        #[cfg(feature = "unverified-writes")]
        (
            "setSleepWindow",
            gc.set_sleep_window(t("2025-12-09T01:00:00Z"), t("2025-12-09T08:00:00Z"), "UTC")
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
        gc.delete_sleep_note(day9().unwrap()).await.unwrap(),
        json!("")
    );
    assert_eq!(
        gc.delete_nap(day9().unwrap(), t("2025-12-09T13:00:00Z"), "UTC")
            .await
            .unwrap(),
        json!("")
    );
}
