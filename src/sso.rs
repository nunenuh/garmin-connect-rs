//! SSO login ticket, ported from `getLoginTicket` and the `handle*` checks in
//! `dist/common/HttpClient.js:273-368` (garmin-connect 1.6.2). The original does not handle
//! MFA (an MFA page ends in its "Ticket not found or MFA" error). Here an MFA page is told
//! apart, as an extension: [`sign_in`] returns an [`MfaChallenge`] and [`login_ticket`] the
//! error [`Error::MfaRequired`]. The flow follows garth 0.4.46's embed sign-in; it has only
//! been run against a fake server.

use crate::error::{Error, Result};
use crate::http::send_text_with_cookies;
use crate::oauth1::encode;
use crate::urls::Urls;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// `CSRF_RE` (`HttpClient.js:61`). JavaScript's `.` excludes all four line terminators.
static CSRF_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"name="_csrf"\s+value="([^\n\r\u{2028}\u{2029}]+?)""#)
        .unwrap_or_else(|e| unreachable!("{e}"))
});
/// `TICKET_RE` (`HttpClient.js:62`).
static TICKET_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"ticket=([^"]+)""#).unwrap_or_else(|e| unreachable!("{e}")));
/// `ACCOUNT_LOCKED_RE` (`HttpClient.js:63`) exactly as it runs: the `\s` escapes were lost
/// in the JavaScript string, leaving `var statuss*=s*"…"` (no spaces allowed).
static ACCOUNT_LOCKED_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"var statuss*=s*"([^"]*)""#).unwrap_or_else(|e| unreachable!("{e}"))
});
/// `PAGE_TITLE_RE` (`HttpClient.js:64`).
static PAGE_TITLE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<title>([^<]*)</title>").unwrap_or_else(|e| unreachable!("{e}")));

/// The browser User-Agent the sign-in POST sends (`HttpClient.js:66`).
const USER_AGENT_BROWSER: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/117.0.0.0 Safari/537.36";

/// `qs.stringify` of string values, keeping order.
fn query(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", encode(k), encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

/// The query string of the sign-in POST, which the MFA check repeats.
fn signin_query(urls: &Urls) -> String {
    let embed = urls.garmin_sso_embed();
    query(&[
        ("id", "gauth-widget"),
        ("embedWidget", "true"),
        ("clientId", "GarminConnect"),
        ("locale", "en"),
        ("gauthHost", &embed),
        ("service", &embed),
        ("source", &embed),
        ("redirectAfterAccountLoginUrl", &embed),
        ("redirectAfterAccountCreationUrl", &embed),
    ])
}

/// Sign in with username and password and return Garmin's service ticket. An MFA page is
/// [`Error::MfaRequired`]; use [`sign_in`] to get the challenge.
pub async fn login_ticket(
    client: &reqwest::Client,
    urls: &Urls,
    username: &str,
    password: &str,
) -> Result<String> {
    match sign_in(client, urls, username, password).await? {
        SignIn::Ticket(ticket) => Ok(ticket),
        SignIn::MfaRequired(_) => Err(Error::MfaRequired),
    }
}

/// What the sign-in page answered.
#[non_exhaustive]
pub enum SignIn {
    /// Signed in: Garmin's service ticket.
    Ticket(String),
    /// Garmin wants a multi-factor code, which it has sent by email or SMS.
    MfaRequired(MfaChallenge),
}

impl std::fmt::Debug for SignIn {
    /// The ticket is a one-time credential and is not shown.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ticket(_) => f.write_str("Ticket(<redacted>)"),
            Self::MfaRequired(challenge) => f.debug_tuple("MfaRequired").field(challenge).finish(),
        }
    }
}

/// What the code's check needs from the sign-in so far: the MFA page's CSRF token, the
/// cookies the answers set (the client keeps no cookie store) and where the sign-in was
/// posted (the check's `Referer`). `Debug` shows the cookie names, never a value. It can be
/// saved (`serde`) to finish the login later, even in another process; the saved form holds
/// the cookie values and the token, so treat it like a session, and it never holds the password.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MfaChallenge {
    csrf: String,
    cookies: Vec<(String, String)>,
    referer: String,
}

impl MfaChallenge {
    /// The `_csrf` token of the MFA page.
    #[must_use]
    pub fn csrf(&self) -> &str {
        &self.csrf
    }

    /// The value of a cookie the sign-in set (a later answer replaced an earlier one).
    #[must_use]
    pub fn cookie(&self, name: &str) -> Option<&str> {
        self.cookies
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// The URL the sign-in form was posted to.
    #[must_use]
    pub fn referer(&self) -> &str {
        &self.referer
    }
}

impl std::fmt::Debug for MfaChallenge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MfaChallenge")
            .field("csrf", &"<redacted>")
            .field(
                "cookies",
                &self.cookies.iter().map(|(k, _)| k).collect::<Vec<_>>(),
            )
            .field("referer", &self.referer)
            .finish()
    }
}

/// Keep the latest value of each cookie name, in the order first seen.
fn merge_cookies(jar: &mut Vec<(String, String)>, set: Vec<(String, String)>) {
    for (name, value) in set {
        match jar.iter_mut().find(|(k, _)| *k == name) {
            Some(slot) => slot.1 = value,
            None => jar.push((name, value)),
        }
    }
}

/// Sign in with username and password: Garmin's service ticket, or the MFA challenge when
/// the answer is an MFA page. The requests are those of [`login_ticket`] in the original.
pub async fn sign_in(
    client: &reqwest::Client,
    urls: &Urls,
    username: &str,
    password: &str,
) -> Result<SignIn> {
    let mut jar = Vec::new();
    let embed = urls.garmin_sso_embed();
    let signin = urls.signin_url();

    // Step 1: the embed page (answer ignored).
    let step1 = format!(
        "{embed}?{}",
        query(&[
            ("clientId", "GarminConnect"),
            ("locale", "en"),
            ("service", &urls.gc_modern())
        ])
    );
    let (_, set) = send_text_with_cookies(client.get(step1)).await?;
    merge_cookies(&mut jar, set);

    // Step 2: the sign-in page, for its CSRF token.
    let step2 = format!(
        "{signin}?{}",
        query(&[
            ("id", "gauth-widget"),
            ("embedWidget", "true"),
            ("locale", "en"),
            ("gauthHost", &embed)
        ])
    );
    let (page, set) = send_text_with_cookies(client.get(step2)).await?;
    merge_cookies(&mut jar, set);
    let csrf = CSRF_RE
        .captures(&page)
        .and_then(|c| c.get(1))
        .ok_or(Error::CsrfNotFound)?
        .as_str()
        .to_owned();

    // Step 3: post the credentials.
    let step3 = format!("{signin}?{}", signin_query(urls));
    let form = reqwest::multipart::Form::new()
        .text("username", username.to_owned())
        .text("password", password.to_owned())
        .text("embed", "true")
        .text("_csrf", csrf);
    let (result, set) = send_text_with_cookies(
        client
            .post(&step3)
            .multipart(form)
            .header("Dnt", "1")
            .header("Origin", urls.garmin_sso_origin())
            .header("Referer", &signin)
            .header(reqwest::header::USER_AGENT, USER_AGENT_BROWSER),
    )
    .await?;
    merge_cookies(&mut jar, set);

    // Same checks, same order: account locked, page title, MFA, ticket.
    if ACCOUNT_LOCKED_RE.is_match(&result) {
        return Err(Error::AccountLocked);
    }
    let title = PAGE_TITLE_RE
        .captures(&result)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str());
    if title.is_some_and(|t| t.contains("Update Phone Number")) {
        return Err(Error::UpdatePhoneNumber);
    }
    // MFA: garth's check, the word in the title. The code is sent by Garmin on its own.
    if title.is_some_and(|t| t.contains("MFA")) {
        let csrf = CSRF_RE
            .captures(&result)
            .and_then(|c| c.get(1))
            .ok_or(Error::CsrfNotFound)?
            .as_str()
            .to_owned();
        return Ok(SignIn::MfaRequired(MfaChallenge {
            csrf,
            cookies: jar,
            referer: step3,
        }));
    }
    TICKET_RE
        .captures(&result)
        .and_then(|c| c.get(1))
        .map(|m| SignIn::Ticket(m.as_str().to_owned()))
        .ok_or(Error::TicketNotFound)
}

/// Check an MFA code: garth's `handle_mfa`. On the right code, Garmin's service ticket. On a
/// wrong one the answer is the MFA page again: the challenge takes its new CSRF token and
/// cookies (so it can be used again) and the error is [`Error::MfaCodeRejected`]. Any other
/// failure leaves the challenge as it was.
pub async fn verify_mfa(
    client: &reqwest::Client,
    urls: &Urls,
    challenge: &mut MfaChallenge,
    code: &str,
) -> Result<String> {
    let url = format!(
        "{}/verifyMFA/loginEnterMfaCode?{}",
        urls.garmin_sso(),
        signin_query(urls)
    );
    let cookie = challenge
        .cookies
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("; ");
    let mut request = client
        .post(url)
        .form(&[
            ("mfa-code", code),
            ("embed", "true"),
            ("_csrf", &challenge.csrf),
            ("fromPage", "setupEnterMfaCode"),
        ])
        .header("Dnt", "1")
        .header("Origin", urls.garmin_sso_origin())
        .header("Referer", &challenge.referer)
        .header(reqwest::header::USER_AGENT, USER_AGENT_BROWSER);
    if !cookie.is_empty() {
        request = request.header(reqwest::header::COOKIE, cookie);
    }
    let (result, set) = send_text_with_cookies(request).await?;

    if ACCOUNT_LOCKED_RE.is_match(&result) {
        return Err(Error::AccountLocked);
    }
    let title = PAGE_TITLE_RE
        .captures(&result)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str());
    if title.is_some_and(|t| t.contains("Update Phone Number")) {
        return Err(Error::UpdatePhoneNumber);
    }
    if let Some(ticket) = TICKET_RE.captures(&result).and_then(|c| c.get(1)) {
        return Ok(ticket.as_str().to_owned());
    }
    if title.is_some_and(|t| t.contains("MFA")) {
        // the code was not accepted: the page is the MFA page again, with a fresh token
        merge_cookies(&mut challenge.cookies, set);
        if let Some(csrf) = CSRF_RE.captures(&result).and_then(|c| c.get(1)) {
            csrf.as_str().clone_into(&mut challenge.csrf);
        }
        return Err(Error::MfaCodeRejected);
    }
    Err(Error::TicketNotFound)
}
