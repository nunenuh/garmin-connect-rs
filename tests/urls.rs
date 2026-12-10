//! Ports `dist/garmin/UrlClass.js` (garmin-connect 1.6.2) and the consumer URL in `HttpClient.js:67`.

use garmin_connect::Urls;

#[test]
fn default_domain_matches_the_javascript_strings() {
    let u = Urls::default();
    assert_eq!(u.gc_modern(), "https://connect.garmin.com/modern");
    assert_eq!(u.garmin_sso_origin(), "https://sso.garmin.com");
    assert_eq!(u.gc_api(), "https://connectapi.garmin.com");
    assert_eq!(u.garmin_sso(), "https://sso.garmin.com/sso");
    assert_eq!(u.garmin_sso_embed(), "https://sso.garmin.com/sso/embed");
    assert_eq!(u.signin_url(), "https://sso.garmin.com/sso/signin");
    assert_eq!(
        u.oauth_url(),
        "https://connectapi.garmin.com/oauth-service/oauth"
    );
    assert_eq!(
        u.user_profile(),
        "https://connectapi.garmin.com/userprofile-service/socialProfile"
    );
    assert_eq!(
        u.oauth_consumer_url(),
        "https://thegarth.s3.amazonaws.com/oauth_consumer.json"
    );
}

#[test]
fn china_domain_changes_every_garmin_host() {
    let u = Urls::new("garmin.cn");
    assert_eq!(u.signin_url(), "https://sso.garmin.cn/sso/signin");
    assert_eq!(
        u.oauth_url(),
        "https://connectapi.garmin.cn/oauth-service/oauth"
    );
    assert_eq!(u.gc_modern(), "https://connect.garmin.cn/modern");
    // the consumer file is not on a Garmin host in the original either
    assert_eq!(
        u.oauth_consumer_url(),
        "https://thegarth.s3.amazonaws.com/oauth_consumer.json"
    );
}

#[test]
fn with_bases_points_every_url_at_a_fake_server_keeping_paths() {
    let base = "http://127.0.0.1:9999";
    let u = Urls::with_bases(
        &format!("{base}/sso.garmin.com"),
        &format!("{base}/connectapi.garmin.com"),
        &format!("{base}/connect.garmin.com/modern"),
    )
    .with_oauth_consumer_url(&format!("{base}/oauth_consumer.json"));
    assert_eq!(u.signin_url(), format!("{base}/sso.garmin.com/sso/signin"));
    assert_eq!(
        u.garmin_sso_embed(),
        format!("{base}/sso.garmin.com/sso/embed")
    );
    assert_eq!(
        u.oauth_url(),
        format!("{base}/connectapi.garmin.com/oauth-service/oauth")
    );
    assert_eq!(
        u.user_profile(),
        format!("{base}/connectapi.garmin.com/userprofile-service/socialProfile")
    );
    assert_eq!(u.gc_modern(), format!("{base}/connect.garmin.com/modern"));
    assert_eq!(
        u.oauth_consumer_url(),
        format!("{base}/oauth_consumer.json")
    );
}

#[test]
fn golden_login_urls_use_these_strings() {
    let path = format!("{}/tests/golden/login_ok.json", env!("CARGO_MANIFEST_DIR"));
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let u = Urls::default();
    let reqs = v["requests"].as_array().unwrap();
    let base = |i: usize| {
        let url = reqs[i]["url"].as_str().unwrap();
        url.split('?').next().unwrap().to_string()
    };
    assert_eq!(base(0), u.oauth_consumer_url());
    assert_eq!(base(1), u.garmin_sso_embed());
    assert_eq!(base(2), u.signin_url());
    assert_eq!(base(3), u.signin_url());
    assert_eq!(base(4), format!("{}/preauthorized", u.oauth_url()));
    assert_eq!(base(5), format!("{}/exchange/user/2.0", u.oauth_url()));
}

#[test]
fn workout_urls_match_the_original() {
    let u = Urls::default();
    assert_eq!(
        u.workouts(),
        "https://connectapi.garmin.com/workout-service/workouts"
    );
    assert_eq!(
        u.workout(Some("9001")),
        "https://connectapi.garmin.com/workout-service/workout/9001"
    );
    // `WORKOUT(id)` is the collection URL for a falsy id.
    assert_eq!(
        u.workout(None),
        "https://connectapi.garmin.com/workout-service/workout"
    );
    assert_eq!(u.workout(Some("")), u.workout(None));
}

#[test]
fn steps_and_heart_rate_urls_match_the_original() {
    let u = Urls::default();
    assert_eq!(
        u.daily_steps(),
        "https://connectapi.garmin.com/usersummary-service/stats/steps/daily/"
    );
    assert_eq!(
        u.daily_heart_rate(),
        "https://connectapi.garmin.com/wellness-service/wellness/dailyHeartRate"
    );
}

#[test]
fn sleep_url_matches_the_original() {
    assert_eq!(
        Urls::default().daily_sleep(),
        "https://connectapi.garmin.com/sleep-service/sleep/dailySleepData"
    );
}

#[test]
fn weight_urls_match_the_original() {
    let u = Urls::default();
    assert_eq!(
        u.daily_weight(),
        "https://connectapi.garmin.com/weight-service/weight/dayview"
    );
    assert_eq!(
        u.update_weight(),
        "https://connectapi.garmin.com/weight-service/user-weight"
    );
}

#[test]
fn hydration_urls_match_the_original() {
    let u = Urls::default();
    assert_eq!(
        u.daily_hydration(),
        "https://connectapi.garmin.com/usersummary-service/usersummary/hydration/allData"
    );
    assert_eq!(
        u.hydration_log(),
        "https://connectapi.garmin.com/usersummary-service/usersummary/hydration/log"
    );
}

#[test]
fn golf_urls_match_the_original() {
    let u = Urls::default();
    assert_eq!(
        u.golf_scorecard_summary(),
        "https://connectapi.garmin.com/gcs-golfcommunity/api/v2/scorecard/summary"
    );
    assert_eq!(
        u.golf_scorecard_detail(),
        "https://connectapi.garmin.com/gcs-golfcommunity/api/v2/scorecard/detail"
    );
}
