//! The sign-in answers with an MFA page. Garmin then sends the code by itself (email or SMS);
//! the library keeps what the code's check needs. The shape of the page and of the follow-up
//! request comes from garth 0.4.46's embed flow (`handle_mfa`): the title contains "MFA", the
//! page carries its own `_csrf`, and the cookies of the earlier answers go with the follow-up.
//! Written against a fake server only; no MFA account has run it.

mod common;

use garmin_connect::sso::SignIn;
use garmin_connect::{http, sso, Error, Urls};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const TICKET: &str = r#"var response_url = "https://sso.garmin.com/sso/embed?ticket=ST-TICKET-1";"#;

fn page(title: &str, extra: &str) -> String {
    format!("<html><head><title>{title}</title></head><body>{extra}</body></html>")
}

fn html(body: String) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body, "text/html")
}

const CSRF_INPUT: &str = r#"<input type="hidden" name="_csrf" value="CSRF123" />"#;
const MFA_CSRF_INPUT: &str = r#"<input type="hidden" name="_csrf" value="MFA-CSRF-9" />"#;

/// A fake SSO whose sign-in POST answers with `signin`.
async fn fake_sso(signin: String) -> MockServer {
    let server = common::fake_garmin().await;
    Mock::given(method("GET"))
        .and(path("/sso/embed"))
        .respond_with(
            html(page("embed", "")).insert_header("set-cookie", "GARMIN-SSO=cookie1; Path=/"),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/sso/signin"))
        .respond_with(
            html(page("GARMIN Authentication Application", CSRF_INPUT))
                .append_header("set-cookie", "JSESSIONID=sess1; Path=/; HttpOnly")
                .append_header("set-cookie", "GARMIN-SSO=cookie2; Path=/"),
        )
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/sso/signin"))
        .respond_with(html(signin).insert_header("set-cookie", "SESSION=after-login; Secure"))
        .mount(&server)
        .await;
    server
}

fn urls(server: &MockServer) -> Urls {
    Urls::with_bases(
        &server.uri(),
        "http://127.0.0.1:1/api-not-used",
        "https://connect.garmin.com/modern",
    )
}

async fn sign_in(signin: String) -> (garmin_connect::Result<SignIn>, MockServer) {
    let server = fake_sso(signin).await;
    let client = http::client(std::time::Duration::from_secs(5)).unwrap();
    let out = sso::sign_in(&client, &urls(&server), "u@example.com", "pw").await;
    (out, server)
}

fn mfa_page() -> String {
    page("GARMIN Authentication Application - MFA", MFA_CSRF_INPUT)
}

#[tokio::test]
async fn an_mfa_page_is_a_challenge_with_its_csrf_and_the_cookies_so_far() {
    let (out, server) = sign_in(mfa_page()).await;
    let SignIn::MfaRequired(challenge) = out.unwrap() else {
        panic!("expected an MFA challenge");
    };
    assert_eq!(challenge.csrf(), "MFA-CSRF-9");
    // a later answer replaces an earlier cookie of the same name
    assert_eq!(challenge.cookie("GARMIN-SSO"), Some("cookie2"));
    assert_eq!(challenge.cookie("JSESSIONID"), Some("sess1"));
    assert_eq!(challenge.cookie("SESSION"), Some("after-login"));
    assert_eq!(challenge.cookie("nope"), None);
    // the same three requests as a plain sign-in; nothing extra is sent to ask for the code
    let got = server.received_requests().await.unwrap();
    assert_eq!(got.len(), 3);
    assert_eq!(got[2].method.as_str(), "POST");
}

#[tokio::test]
async fn the_challenge_remembers_where_the_sign_in_went() {
    let (out, server) = sign_in(mfa_page()).await;
    let SignIn::MfaRequired(challenge) = out.unwrap() else {
        panic!("expected an MFA challenge");
    };
    let got = server.received_requests().await.unwrap();
    let post = &got[2].url;
    let expected = format!("{}?{}", post.path(), post.query().unwrap());
    assert!(
        challenge.referer().ends_with(&expected),
        "{} vs {expected}",
        challenge.referer()
    );
}

#[tokio::test]
async fn debug_shows_no_csrf_and_no_cookie_values() {
    let (out, _server) = sign_in(mfa_page()).await;
    let shown = format!("{:?}", out.unwrap());
    for secret in ["MFA-CSRF-9", "cookie2", "sess1", "after-login"] {
        assert!(!shown.contains(secret), "{shown}");
    }
    assert!(shown.contains("JSESSIONID"), "{shown}");
}

#[tokio::test]
async fn login_ticket_reports_mfa_instead_of_ticket_not_found() {
    let server = fake_sso(mfa_page()).await;
    let client = http::client(std::time::Duration::from_secs(5)).unwrap();
    let err = sso::login_ticket(&client, &urls(&server), "u@example.com", "pw")
        .await
        .unwrap_err();
    assert!(matches!(err, Error::MfaRequired), "{err}");
    assert!(err
        .to_string()
        .starts_with("login needs a multi-factor code"));
}

#[tokio::test]
async fn an_mfa_page_without_a_csrf_is_a_csrf_error() {
    let (out, _s) = sign_in(page("GARMIN Authentication Application - MFA", "")).await;
    assert!(matches!(out.unwrap_err(), Error::CsrfNotFound));
}

#[tokio::test]
async fn only_the_title_counts_as_the_mfa_signal() {
    // "MFA" in the body (an error message, a script) is not a challenge
    let (out, _s) = sign_in(page(
        "GARMIN Authentication Application",
        "Invalid sign in. Enable MFA in your account.",
    ))
    .await;
    assert!(matches!(out.unwrap_err(), Error::TicketNotFound));
}

#[tokio::test]
async fn the_locked_account_and_phone_checks_come_before_mfa() {
    let (out, _s) = sign_in(page(
        "GARMIN Authentication Application - MFA",
        r#"var status="LOCKED";"#,
    ))
    .await;
    assert!(matches!(out.unwrap_err(), Error::AccountLocked));
    let (out, _s) = sign_in(page("Update Phone Number MFA", "")).await;
    assert!(matches!(out.unwrap_err(), Error::UpdatePhoneNumber));
}

#[tokio::test]
async fn a_ticket_page_is_a_ticket() {
    let (out, _s) = sign_in(page("Success", TICKET)).await;
    match out.unwrap() {
        SignIn::Ticket(t) => assert_eq!(t, "ST-TICKET-1"),
        other => panic!("{other:?}"),
    }
}
