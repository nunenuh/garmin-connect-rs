//! SSO login ticket, ported from `getLoginTicket` and the `handle*` checks in
//! `dist/common/HttpClient.js:273-368` (garmin-connect 1.6.2). As in the original, MFA is
//! not supported: an MFA page ends in the "Ticket not found or MFA" error.

use crate::error::{Error, Result};
use crate::http::send_text;
use crate::oauth1::encode;
use crate::urls::Urls;
use regex::Regex;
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

/// Sign in with username and password and return Garmin's service ticket.
pub async fn login_ticket(
    client: &reqwest::Client,
    urls: &Urls,
    username: &str,
    password: &str,
) -> Result<String> {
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
    send_text(client.get(step1)).await?;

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
    let page = send_text(client.get(step2)).await?;
    let csrf = CSRF_RE
        .captures(&page)
        .and_then(|c| c.get(1))
        .ok_or(Error::CsrfNotFound)?
        .as_str()
        .to_owned();

    // Step 3: post the credentials.
    let step3 = format!(
        "{signin}?{}",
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
    );
    let form = reqwest::multipart::Form::new()
        .text("username", username.to_owned())
        .text("password", password.to_owned())
        .text("embed", "true")
        .text("_csrf", csrf);
    let result = send_text(
        client
            .post(step3)
            .multipart(form)
            .header("Dnt", "1")
            .header("Origin", urls.garmin_sso_origin())
            .header("Referer", &signin)
            .header(reqwest::header::USER_AGENT, USER_AGENT_BROWSER),
    )
    .await?;

    // Same checks, same order: account locked, page title, MFA (does nothing), ticket.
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
    TICKET_RE
        .captures(&result)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_owned())
        .ok_or(Error::TicketNotFound)
}
