//! The two-step login: `start_login` answers `MfaRequired(challenge)` for an MFA account,
//! `resume_login(&mut challenge, code)` checks the code and finishes the login. The follow-up
//! request is modelled on garth 0.4.46's embed flow. Fake server only; no MFA account has run
//! this.

mod common;

use garmin_connect::{Credentials, Error, GarminConnect, LoginOutcome, MfaChallenge};
use serde_json::json;
use wiremock::matchers::{body_string_contains, method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

fn page(title: &str, extra: &str) -> String {
    format!("<html><head><title>{title}</title></head><body>{extra}</body></html>")
}

fn html(body: String) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body, "text/html")
}

fn csrf(v: &str) -> String {
    format!(r#"<input type="hidden" name="_csrf" value="{v}" />"#)
}

/// A fake Garmin where the sign-in asks for MFA (or not), and `GOOD` is the right code.
async fn fake(mfa: bool) -> MockServer {
    let s = common::fake_garmin().await;
    Mock::given(method("GET"))
        .and(path("/oauth_consumer.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "consumer_key": "CK", "consumer_secret": "CS"
        })))
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path("/sso/embed"))
        .respond_with(html(page("embed", "")).insert_header("set-cookie", "GARMIN-SSO=c1; Path=/"))
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path("/sso/signin"))
        .respond_with(
            html(page("GARMIN Authentication Application", &csrf("CSRF123")))
                .insert_header("set-cookie", "JSESSIONID=sess1; Path=/; HttpOnly"),
        )
        .mount(&s)
        .await;
    let signin = if mfa {
        page(
            "GARMIN Authentication Application - MFA",
            &csrf("MFA-CSRF-1"),
        )
    } else {
        page("Success", r#"embed?ticket=ST-TICKET-1";"#)
    };
    Mock::given(method("POST"))
        .and(path("/sso/signin"))
        .respond_with(html(signin))
        .mount(&s)
        .await;
    // the right code first (mounted first wins), any other code is an MFA page again
    Mock::given(method("POST"))
        .and(path("/sso/verifyMFA/loginEnterMfaCode"))
        .and(body_string_contains("mfa-code=GOOD"))
        .respond_with(html(page("Success", r#"embed?ticket=ST-MFA-2";"#)))
        .mount(&s)
        .await;
    Mock::given(method("POST"))
        .and(path("/sso/verifyMFA/loginEnterMfaCode"))
        .respond_with(
            html(page(
                "GARMIN Authentication Application - MFA",
                &csrf("MFA-CSRF-NEXT"),
            ))
            .insert_header("set-cookie", "JSESSIONID=sess2; Path=/"),
        )
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path("/oauth-service/oauth/preauthorized"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_raw("oauth_token=OT1&oauth_token_secret=OS1", "text/plain"),
        )
        .mount(&s)
        .await;
    Mock::given(method("POST"))
        .and(path("/oauth-service/oauth/exchange/user/2.0"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "scope": "x", "jti": "j", "access_token": "AT1", "token_type": "Bearer",
            "refresh_token": "RT1", "expires_in": 3600, "refresh_token_expires_in": 7200
        })))
        .mount(&s)
        .await;
    s
}

fn client(server: &MockServer) -> GarminConnect {
    GarminConnect::builder(Credentials::new("user@example.com", "secret-pw"))
        .base_urls(
            &server.uri(),
            &server.uri(),
            "https://connect.garmin.com/modern",
        )
        .oauth_consumer_url(&format!("{}/oauth_consumer.json", server.uri()))
        .clock(std::sync::Arc::new(common::Frozen))
        .build()
        .unwrap()
}

async fn challenge_of(gc: &GarminConnect) -> MfaChallenge {
    match gc.start_login().await.unwrap() {
        LoginOutcome::MfaRequired(c) => c,
        other => panic!("expected MFA, got {other:?}"),
    }
}

fn verify_requests(reqs: &[Request]) -> Vec<&Request> {
    reqs.iter()
        .filter(|r| r.url.path() == "/sso/verifyMFA/loginEnterMfaCode")
        .collect()
}

#[tokio::test]
async fn an_account_without_mfa_logs_in_in_one_step() {
    let server = fake(false).await;
    let gc = client(&server);
    assert!(matches!(
        gc.start_login().await.unwrap(),
        LoginOutcome::LoggedIn
    ));
    assert!(gc.export_token().await.is_ok());
}

#[tokio::test]
async fn an_mfa_account_gets_a_challenge_and_no_tokens_yet() {
    let server = fake(true).await;
    let gc = client(&server);
    let c = challenge_of(&gc).await;
    assert_eq!(c.csrf(), "MFA-CSRF-1");
    assert!(
        gc.export_token().await.is_err(),
        "no tokens before the code"
    );
    // and the one-step login says why it stopped
    let err = gc.login().await.unwrap_err();
    assert!(matches!(err, Error::MfaRequired), "{err}");
}

#[tokio::test]
async fn the_right_code_finishes_the_login() {
    let server = fake(true).await;
    let gc = client(&server);
    let mut c = challenge_of(&gc).await;
    gc.resume_login(&mut c, "GOOD").await.unwrap();
    let (o1, o2) = gc.export_token().await.unwrap();
    assert_eq!(o1.oauth_token(), Some("OT1"));
    assert_eq!(o2.access_token(), Some("AT1"));
    // the ticket the code check returned is the one the OAuth1 step used
    let reqs = server.received_requests().await.unwrap();
    let pre = reqs
        .iter()
        .find(|r| r.url.path() == "/oauth-service/oauth/preauthorized")
        .unwrap();
    assert!(pre.url.query().unwrap().contains("ticket=ST-MFA-2"));
}

#[tokio::test]
async fn the_code_check_is_what_garth_sends() {
    let server = fake(true).await;
    let gc = client(&server);
    let mut c = challenge_of(&gc).await;
    gc.resume_login(&mut c, "GOOD").await.unwrap();
    let reqs = server.received_requests().await.unwrap();
    let signin_post = reqs
        .iter()
        .find(|r| r.method.as_str() == "POST" && r.url.path() == "/sso/signin")
        .unwrap();
    let verify = verify_requests(&reqs);
    assert_eq!(verify.len(), 1);
    let v = verify[0];
    assert_eq!(v.method.as_str(), "POST");
    // the sign-in's query string, a urlencoded form, the page's own csrf
    assert_eq!(v.url.query(), signin_post.url.query());
    let header = |name: &str| v.headers.get(name).map(|h| h.to_str().unwrap().to_owned());
    assert_eq!(
        header("content-type").as_deref(),
        Some("application/x-www-form-urlencoded")
    );
    let body = String::from_utf8_lossy(&v.body).into_owned();
    let mut fields: Vec<_> = body.split('&').collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        [
            "_csrf=MFA-CSRF-1",
            "embed=true",
            "fromPage=setupEnterMfaCode",
            "mfa-code=GOOD"
        ]
    );
    // the cookies of the earlier answers, and the sign-in URL as referer
    let cookie = header("cookie").unwrap();
    assert!(
        cookie.contains("JSESSIONID=sess1") && cookie.contains("GARMIN-SSO=c1"),
        "{cookie}"
    );
    let referer = header("referer").unwrap();
    assert!(referer.ends_with(&format!("/sso/signin?{}", signin_post.url.query().unwrap())));
}

#[tokio::test]
async fn a_wrong_code_leaves_the_challenge_usable_with_the_new_csrf() {
    let server = fake(true).await;
    let gc = client(&server);
    let mut c = challenge_of(&gc).await;
    for _ in 0..2 {
        let err = gc.resume_login(&mut c, "BAD").await.unwrap_err();
        assert!(matches!(err, Error::MfaCodeRejected), "{err}");
        assert_eq!(c.csrf(), "MFA-CSRF-NEXT");
        assert_eq!(c.cookie("JSESSIONID"), Some("sess2"));
    }
    assert!(gc.export_token().await.is_err());
    gc.resume_login(&mut c, "GOOD").await.unwrap();
    let reqs = server.received_requests().await.unwrap();
    let bodies: Vec<String> = verify_requests(&reqs)
        .iter()
        .map(|r| String::from_utf8_lossy(&r.body).into_owned())
        .collect();
    assert_eq!(bodies.len(), 3);
    assert!(bodies[0].contains("_csrf=MFA-CSRF-1"));
    assert!(bodies[1].contains("_csrf=MFA-CSRF-NEXT"));
    assert!(bodies[2].contains("_csrf=MFA-CSRF-NEXT"));
    let cookies: Vec<String> = verify_requests(&reqs)
        .iter()
        .map(|r| {
            r.headers
                .get("cookie")
                .unwrap()
                .to_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert!(cookies[0].contains("JSESSIONID=sess1"));
    assert!(cookies[2].contains("JSESSIONID=sess2"), "{}", cookies[2]);
    assert!(gc.export_token().await.is_ok());
}

#[tokio::test]
async fn the_challenge_survives_a_round_trip_through_json_and_a_new_client() {
    let server = fake(true).await;
    let first = client(&server);
    let c = challenge_of(&first).await;
    let saved = serde_json::to_string(&c).unwrap();
    assert!(!saved.contains("secret-pw"), "the password is not saved");
    drop(first);

    // a later process: a client that never logged in, the state read back
    let second = client(&server);
    let mut back: MfaChallenge = serde_json::from_str(&saved).unwrap();
    assert_eq!(back, c);
    second.resume_login(&mut back, "GOOD").await.unwrap();
    assert!(second.export_token().await.is_ok());
    // the consumer was fetched for it
    let reqs = server.received_requests().await.unwrap();
    let consumers = reqs
        .iter()
        .filter(|r| r.url.path() == "/oauth_consumer.json")
        .count();
    assert_eq!(consumers, 2);
}

#[tokio::test]
async fn debug_of_the_outcome_hides_the_csrf_and_the_cookie_values() {
    let server = fake(true).await;
    let gc = client(&server);
    let shown = format!("{:?}", gc.start_login().await.unwrap());
    for secret in ["MFA-CSRF-1", "sess1", "secret-pw"] {
        assert!(!shown.contains(secret), "{shown}");
    }
}

#[tokio::test]
async fn other_answers_to_the_code_check_are_not_a_rejected_code() {
    let server = common::fake_garmin().await;
    Mock::given(method("POST"))
        .and(path("/sso/verifyMFA/loginEnterMfaCode"))
        .respond_with(html(page("GARMIN Authentication Application", "Invalid")))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/oauth_consumer.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "consumer_key": "CK", "consumer_secret": "CS"
        })))
        .mount(&server)
        .await;
    let gc = client(&server);
    let mut c: MfaChallenge = serde_json::from_value(json!({
        "csrf": "X", "cookies": [], "referer": "https://sso.garmin.com/sso/signin?a=b"
    }))
    .unwrap();
    let err = gc.resume_login(&mut c, "GOOD").await.unwrap_err();
    assert!(matches!(err, Error::TicketNotFound), "{err}");
}

#[tokio::test]
async fn a_server_error_on_the_code_check_keeps_the_challenge_as_it_was() {
    let server = fake(true).await;
    let gc = client(&server);
    let mut c = challenge_of(&gc).await;
    let before = c.clone();
    server.reset().await;
    Mock::given(method("GET"))
        .and(path("/oauth_consumer.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "consumer_key": "CK", "consumer_secret": "CS"
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/sso/verifyMFA/loginEnterMfaCode"))
        .respond_with(ResponseTemplate::new(500).set_body_raw("<h1>down</h1>", "text/html"))
        .mount(&server)
        .await;
    let err = gc.resume_login(&mut c, "GOOD").await.unwrap_err();
    assert!(err.to_string().starts_with("ERROR: (500)"), "{err}");
    assert_eq!(c, before);
}
