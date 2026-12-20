//! The HTTP client and the error format of `handleHttpError` (`dist/common/HttpClient.js:235`,
//! garmin-connect 1.6.2), and the authenticated layer above it: the Bearer header,
//! refresh-on-401 and the retry after a 429. Hidden from the docs; not part of the stable API.

use crate::error::{Error, Result};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, USER_AGENT};
use std::time::Duration;

/// axios's default `Accept` header, which every request of the original carries.
pub(crate) const AXIOS_ACCEPT: &str = "application/json, text/plain, */*";
/// axios 1.18.1's default `User-Agent` (the version vert resolves).
pub(crate) const AXIOS_USER_AGENT: &str = "axios/1.18.1";

/// A client that sends the same default headers as the original's axios instance.
///
/// Differences that are transport-only: no cookie store (axios on Node keeps none either),
/// `Accept-Encoding: gzip, deflate, br` (axios also lists the obsolete `compress`),
/// and every request has `timeout` (the original has none).
pub fn client(timeout: Duration) -> Result<reqwest::Client> {
    let mut headers = HeaderMap::new();
    headers.insert(ACCEPT, HeaderValue::from_static(AXIOS_ACCEPT));
    headers.insert(USER_AGENT, HeaderValue::from_static(AXIOS_USER_AGENT));
    reqwest::Client::builder()
        .default_headers(headers)
        .timeout(timeout)
        .build()
        .map_err(Error::transport)
}

/// The body as text, the way axios's Node adapter makes it: UTF-8 with a leading BOM
/// dropped (`utils.stripBOM`).
async fn body_text(response: reqwest::Response) -> Result<String> {
    let text = response.text().await.map_err(Error::transport)?;
    Ok(match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_owned(),
        None => text,
    })
}

/// Send, and turn a non-2xx answer into the original's error. Returns the body text.
pub(crate) async fn send_text(request: reqwest::RequestBuilder) -> Result<String> {
    send_text_with_cookies(request).await.map(|(text, _)| text)
}

/// `send_text`, also returning the `name=value` pair of each `Set-Cookie` the answer carried
/// (attributes dropped). The client keeps no cookie store; the MFA step reads these.
pub(crate) async fn send_text_with_cookies(
    request: reqwest::RequestBuilder,
) -> Result<(String, Vec<(String, String)>)> {
    let response = request.send().await.map_err(Error::transport)?;
    let status = response.status();
    let cookies = response
        .headers()
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .filter_map(|v| v.split(';').next())
        .filter_map(|pair| pair.split_once('='))
        .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
        .collect();
    let text = body_text(response).await?;
    if status.is_success() {
        Ok((text, cookies))
    } else {
        Err(http_error(status, &text))
    }
}

/// `handleHttpError`: `ERROR: (<status>), <statusText>, <JSON.stringify(data)>`, where
/// axios has already tried `JSON.parse` on the body (so JSON is re-serialised compactly
/// and anything else becomes a JSON string).
pub(crate) fn http_error(status: reqwest::StatusCode, body: &str) -> Error {
    let data = match serde_json::from_str::<serde_json::Value>(body) {
        Ok(v) => v.to_string(),
        Err(_) => serde_json::Value::String(body.to_owned()).to_string(),
    };
    http_error_raw(status, &data)
}

/// `handleHttpError` with `data` already in its `JSON.stringify` form.
fn http_error_raw(status: reqwest::StatusCode, data: &str) -> Error {
    Error::Http(format!(
        "ERROR: ({}), {}, {data}",
        status.as_u16(),
        status.canonical_reason().unwrap_or_default()
    ))
}

/// `JSON.stringify(buffer)` of a Node `Buffer`: `{"type":"Buffer","data":[…]}`.
fn buffer_json(bytes: &[u8]) -> String {
    serde_json::json!({ "type": "Buffer", "data": bytes }).to_string()
}

/// What axios's `buildURL` encodes in param keys and values: `encodeURIComponent`, then
/// `:`, `$` and `,` put back. (A space becomes `+` afterwards.) The URL parser then
/// escapes `'` in the query, as `new URL` does in axios's Node adapter.
const AXIOS_PARAM: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'!')
    .remove(b'~')
    .remove(b'*')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')')
    .remove(b':')
    .remove(b'$')
    .remove(b',');

fn axios_encode(s: &str) -> String {
    percent_encoding::utf8_percent_encode(s, AXIOS_PARAM)
        .to_string()
        .replace("%20", "+")
}

/// axios `buildURL(url, params)`: drop `None`, join `k=v` with `&`, cut any `#fragment`,
/// and append with `?` or `&`.
pub(crate) fn with_query(url: &str, query: &[(&str, Option<&str>)]) -> String {
    let serialized = query
        .iter()
        .filter_map(|(k, v)| v.map(|v| format!("{}={}", axios_encode(k), axios_encode(v))))
        .collect::<Vec<_>>()
        .join("&");
    if serialized.is_empty() {
        return url.to_owned();
    }
    let base = url.split_once('#').map_or(url, |(b, _)| b);
    let sep = if base.contains('?') { '&' } else { '?' };
    format!("{base}{sep}{serialized}")
}

/// form-data's boundary: 26 dashes and 24 random hex digits (`randomBytes(12)`).
fn boundary() -> String {
    use rand::RngExt;
    let mut rng = rand::rng();
    let hex = (0..12).fold(String::new(), |mut hex, _| {
        let _ = write!(hex, "{:02x}", rng.random::<u8>());
        hex
    });
    format!("{}{hex}", "-".repeat(26))
}

/// form-data's `escapeHeaderParam`: CR, LF and `"` become `%0D`, `%0A` and `%22`.
fn escape_header_param(s: &str) -> String {
    s.replace('\r', "%0D")
        .replace('\n', "%0A")
        .replace('"', "%22")
}

/// form-data's layout for one file part.
fn multipart_body(part: &FilePart<'_>, boundary: &str) -> (String, Vec<u8>) {
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"{}\"; filename=\"{}\"\r\nContent-Type: {}\r\n\r\n",
        escape_header_param(part.field),
        escape_header_param(part.filename),
        // a CR or LF here would end the header and let the caller start another one
        part.content_type.replace(['\r', '\n'], "")
    )
    .into_bytes();
    body.extend_from_slice(part.bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

use crate::auth::Auth;
use crate::clock::Clock;
use crate::token::{OAuth1Token, OAuth2Token, Tokens};
use crate::urls::Urls;
use reqwest::{Method, StatusCode};
use serde_json::Value;
use std::fmt::Write as _;
use std::sync::Arc;

/// The original `HttpClient`: holds the tokens, adds `Authorization: Bearer …`, and on a
/// 401 refreshes once and retries once.
///
/// Unlike the original there is no process-wide "refresh in progress" flag. One refresh
/// runs at a time per client (a `tokio::sync::Mutex`, released even if the caller is
/// dropped); requests that hit a 401 while it runs use its new token, or get its error.
/// A failed, timed-out or abandoned refresh leaves the old token, so the next request can
/// try again.
pub struct HttpClient {
    http: reqwest::Client,
    state: tokio::sync::Mutex<State>,
    refresh_deadline: Duration,
    rate_limit_retries: u32,
    rate_limit_backoff: Duration,
}

/// The default number of retries after a 429 or 427 on an API request.
pub const DEFAULT_RATE_LIMIT_RETRIES: u32 = 3;
/// The default first wait after a 429 or 427 (it doubles each retry, up to 30 s).
pub const DEFAULT_RATE_LIMIT_BACKOFF: Duration = Duration::from_secs(1);
/// The longest wait between two tries, and so the longest `Retry-After` a call waits for.
const MAX_RATE_LIMIT_WAIT: Duration = Duration::from_secs(60);
/// The longest wait of the doubling backoff itself.
const MAX_RATE_LIMIT_BACKOFF: Duration = Duration::from_secs(30);

struct State {
    auth: Auth,
    /// Finished refresh attempts.
    epoch: u64,
    /// The text of the last failed refresh, for requests that waited on it.
    last_refresh_error: Option<String>,
}

/// What goes in the request body.
enum Body<'a> {
    /// No data: `Content-Type: application/x-www-form-urlencoded`, empty body (axios with `null`).
    Empty,
    /// No data and no `Content-Type`, as `requests` sends a body-less call (the extension
    /// writes: Garmin answers 415 to the form `Content-Type` of [`Body::Empty`]).
    Bare,
    /// A JSON value: `Content-Type: application/json`.
    Json(&'a Value),
    /// Ready-made bytes with their `Content-Type` (the multipart upload). Kept, so a retry
    /// after a refresh sends them again.
    Raw {
        content_type: String,
        bytes: Vec<u8>,
    },
}

/// One file in a `multipart/form-data` upload, as `form-data`'s `append(field, stream)`.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct FilePart<'a> {
    /// The form field name (`userfile` for activity uploads).
    pub field: &'a str,
    /// The file name sent in `Content-Disposition` (form-data sends the base name).
    /// CR, LF and `"` are escaped as `%0D`, `%0A` and `%22`, like form-data.
    pub filename: &'a str,
    /// The part's `Content-Type` (form-data looks it up from the file extension).
    pub content_type: &'a str,
    /// The file contents.
    pub bytes: &'a [u8],
}

impl<'a> FilePart<'a> {
    /// A part for form field `field`, sent as file `filename` with the given `Content-Type`.
    #[must_use]
    pub const fn new(
        field: &'a str,
        filename: &'a str,
        content_type: &'a str,
        bytes: &'a [u8],
    ) -> Self {
        Self {
            field,
            filename,
            content_type,
            bytes,
        }
    }
}

impl HttpClient {
    /// A client with no tokens. `refresh_deadline` bounds each token refresh.
    pub fn new(
        http: reqwest::Client,
        urls: Urls,
        clock: Arc<dyn Clock>,
        refresh_deadline: Duration,
    ) -> Self {
        let auth = Auth::new(http.clone(), urls, clock);
        Self {
            http,
            state: tokio::sync::Mutex::new(State {
                auth,
                epoch: 0,
                last_refresh_error: None,
            }),
            refresh_deadline,
            rate_limit_retries: DEFAULT_RATE_LIMIT_RETRIES,
            rate_limit_backoff: DEFAULT_RATE_LIMIT_BACKOFF,
        }
    }

    /// Hold an `OAuth2` token made of only this access token (no `OAuth1` token).
    pub fn seed_access_token(&mut self, access_token: &str) {
        let mut map = serde_json::Map::new();
        map.insert(
            "access_token".to_owned(),
            Value::String(access_token.to_owned()),
        );
        self.state.get_mut().auth.tokens_mut().oauth2 = Some(OAuth2Token::from_map(map));
    }

    /// Retry a 429 or 427 up to `retries` times, waiting `backoff`, then twice that, and so on
    /// (or what `Retry-After` says). Only API requests are retried, never the sign-in, the
    /// code check or the token refresh.
    #[must_use]
    pub fn with_rate_limit(mut self, retries: u32, backoff: Duration) -> Self {
        self.rate_limit_retries = retries;
        self.rate_limit_backoff = backoff;
        self
    }

    /// `login(username, password)`.
    pub async fn login(&self, username: &str, password: &str) -> Result<()> {
        self.state.lock().await.auth.login(username, password).await
    }

    /// `login`, first step of the two-step form (extension).
    pub async fn start_login(
        &self,
        username: &str,
        password: &str,
    ) -> Result<crate::auth::LoginOutcome> {
        self.state
            .lock()
            .await
            .auth
            .start_login(username, password)
            .await
    }

    /// `login`, second step: check the MFA code (extension).
    pub async fn resume_login(
        &self,
        challenge: &mut crate::sso::MfaChallenge,
        code: &str,
    ) -> Result<()> {
        self.state
            .lock()
            .await
            .auth
            .resume_login(challenge, code)
            .await
    }

    /// A copy of the tokens held.
    pub async fn tokens(&self) -> Tokens {
        self.state.lock().await.auth.tokens().clone()
    }

    /// `loadToken(oauth1, oauth2)`.
    pub async fn load_tokens(&self, oauth1: OAuth1Token, oauth2: OAuth2Token) {
        self.state
            .lock()
            .await
            .auth
            .tokens_mut()
            .load(oauth1, oauth2);
    }

    /// `loadTokenByFile(dir)`, under the client's lock so a refresh cannot interleave.
    pub async fn load_tokens_from_dir(&self, dir: &std::path::Path) -> Result<()> {
        self.state.lock().await.auth.tokens_mut().load_from_dir(dir)
    }

    /// Replace all tokens.
    pub async fn set_tokens(&self, tokens: Tokens) {
        *self.state.lock().await.auth.tokens_mut() = tokens;
    }

    /// `get(url)`: the response body, parsed as JSON when it is JSON, else a string.
    pub async fn get(&self, url: &str) -> Result<Value> {
        finish(self.request(Method::GET, url, Body::Empty, false).await?).await
    }

    /// `get(url, { params })`: `None` values are left out, the rest are encoded like
    /// axios and appended to any query already in `url`.
    pub async fn get_with_query(&self, url: &str, query: &[(&str, Option<&str>)]) -> Result<Value> {
        self.get(&with_query(url, query)).await
    }

    /// `get(url, { responseType: 'arraybuffer' })`: the body as bytes. On an error status
    /// the message shows the body as a Node `Buffer` in JSON, as the original's does.
    pub async fn get_bytes(&self, url: &str) -> Result<Vec<u8>> {
        let response = self.request(Method::GET, url, Body::Empty, false).await?;
        let status = response.status();
        let bytes = response.bytes().await.map_err(Error::transport)?;
        if !status.is_success() {
            return Err(http_error_raw(status, &buffer_json(&bytes)));
        }
        Ok(bytes.to_vec())
    }

    /// `get(url)` for the text downloads (TCX, GPX, KML): the body as text, not
    /// parsed as JSON, with a leading BOM dropped like the original's `get`.
    pub async fn get_text(&self, url: &str) -> Result<String> {
        let response = self.request(Method::GET, url, Body::Empty, false).await?;
        let status = response.status();
        let text = body_text(response).await?;
        if status.is_success() {
            Ok(text)
        } else {
            Err(http_error(status, &text))
        }
    }

    /// `post(url, form)` with a `form-data` multipart body holding one file. The body has
    /// form-data's layout and boundary shape, so only the random boundary token differs.
    /// Unlike the original, a retry after a refresh sends the file again.
    pub async fn post_multipart(&self, url: &str, part: &FilePart<'_>) -> Result<Value> {
        let (content_type, bytes) = multipart_body(part, &boundary());
        let body = Body::Raw {
            content_type,
            bytes,
        };
        finish(self.request(Method::POST, url, body, false).await?).await
    }

    /// A `POST` with no body and no `Content-Type`, as python-garminconnect sends one.
    pub async fn post_bare(&self, url: &str) -> Result<Value> {
        finish(self.request(Method::POST, url, Body::Bare, false).await?).await
    }

    /// A `PUT` with no body and no `Content-Type`, as python-garminconnect sends one.
    pub async fn put_bare(&self, url: &str) -> Result<Value> {
        finish(self.request(Method::PUT, url, Body::Bare, false).await?).await
    }

    /// `post(url, data)`.
    pub async fn post(&self, url: &str, data: Option<&Value>) -> Result<Value> {
        finish(
            self.request(Method::POST, url, body_of(data), false)
                .await?,
        )
        .await
    }

    /// `put(url, data)`.
    pub async fn put(&self, url: &str, data: Option<&Value>) -> Result<Value> {
        finish(self.request(Method::PUT, url, body_of(data), false).await?).await
    }

    /// A real `DELETE` (no override header, no body), as python-garminconnect sends it for the
    /// calendar. The original's own `delete` is a POST with an override header.
    pub async fn delete_verb(&self, url: &str) -> Result<Value> {
        finish(
            self.request(Method::DELETE, url, Body::Empty, false)
                .await?,
        )
        .await
    }

    /// A real `DELETE` that carries a JSON body (no override header), as python-garminconnect
    /// sends the nutrition food-log delete.
    pub async fn delete_json(&self, url: &str, data: &Value) -> Result<Value> {
        finish(
            self.request(Method::DELETE, url, Body::Json(data), false)
                .await?,
        )
        .await
    }

    /// `delete(url)`: a POST with `X-Http-Method-Override: DELETE`, as the original sends it.
    pub async fn delete(&self, url: &str) -> Result<Value> {
        finish(self.request(Method::POST, url, Body::Empty, true).await?).await
    }

    async fn request(
        &self,
        method: Method,
        url: &str,
        body: Body<'_>,
        delete: bool,
    ) -> Result<reqwest::Response> {
        let (sent, epoch) = {
            let s = self.state.lock().await;
            (access_token(&s.auth), s.epoch)
        };
        let response = self
            .send_limited(&method, url, &body, delete, sent.as_deref())
            .await?;
        if response.status() != StatusCode::UNAUTHORIZED {
            return Ok(response);
        }
        let Some(sent) = sent else {
            return Err(Error::NotLoggedIn);
        };
        // without an `OAuth1` token there is nothing to refresh with: the 401 is the answer
        if self.state.lock().await.auth.tokens().oauth1.is_none() {
            return Ok(response);
        }
        let fresh = self.token_after_401(&sent, epoch).await?;
        self.send_limited(&method, url, &body, delete, Some(&fresh))
            .await
    }

    /// `send`, and on a 429 or 427 wait and send again, up to the configured retries. A
    /// `Retry-After` in seconds is the wait (longer than a minute is not waited for); else
    /// the backoff doubles from its start up to 30 s. When the retries run out it is
    /// [`Error::RateLimited`].
    async fn send_limited(
        &self,
        method: &Method,
        url: &str,
        body: &Body<'_>,
        delete: bool,
        token: Option<&str>,
    ) -> Result<reqwest::Response> {
        let mut attempt: u32 = 0;
        loop {
            let response = self.send(method, url, body, delete, token).await?;
            let status = response.status().as_u16();
            if status != 429 && status != 427 {
                return Ok(response);
            }
            let retry_after_secs = response
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.trim().parse::<u64>().ok());
            let wait = match retry_after_secs {
                Some(secs) => Duration::from_secs(secs),
                None => self
                    .rate_limit_backoff
                    .saturating_mul(2u32.saturating_pow(attempt))
                    .min(MAX_RATE_LIMIT_BACKOFF),
            };
            if attempt >= self.rate_limit_retries || wait > MAX_RATE_LIMIT_WAIT {
                return Err(Error::RateLimited {
                    status,
                    retry_after_secs,
                });
            }
            attempt += 1;
            tokio::time::sleep(wait).await;
        }
    }

    /// The token to retry with after a 401 on `sent`, refreshing only if nobody else has.
    async fn token_after_401(&self, sent: &str, seen_epoch: u64) -> Result<String> {
        let mut s = self.state.lock().await;
        match access_token(&s.auth) {
            Some(current) if current != sent => return Ok(current),
            None => return Err(Error::NotLoggedIn),
            Some(_) => {}
        }
        if s.epoch != seen_epoch {
            let text = s
                .last_refresh_error
                .clone()
                .unwrap_or_else(|| Error::NoTokens.to_string());
            return Err(Error::RefreshFailed(text));
        }
        let outcome = match tokio::time::timeout(
            self.refresh_deadline,
            s.auth.refresh_oauth2_token(),
        )
        .await
        {
            Ok(r) => r,
            Err(_) => Err(Error::RefreshTimeout(self.refresh_deadline.as_millis())),
        };
        s.epoch += 1;
        match outcome {
            Ok(()) => {
                s.last_refresh_error = None;
                access_token(&s.auth).ok_or(Error::NoTokens)
            }
            Err(e) => {
                s.last_refresh_error = Some(e.to_string());
                Err(e)
            }
        }
    }

    async fn send(
        &self,
        method: &Method,
        url: &str,
        body: &Body<'_>,
        delete: bool,
        token: Option<&str>,
    ) -> Result<reqwest::Response> {
        let mut request = self.http.request(method.clone(), url);
        if let Some(t) = token {
            let bearer = format!("Bearer {t}");
            request = match HeaderValue::from_str(&bearer) {
                Ok(mut value) => {
                    // kept out of Debug output and marked secret for HTTP/2 header compression
                    value.set_sensitive(true);
                    request.header(reqwest::header::AUTHORIZATION, value)
                }
                // not a legal header value: let the request builder report it
                Err(_) => request.header(reqwest::header::AUTHORIZATION, bearer),
            };
        }
        if delete {
            request = request.header("X-Http-Method-Override", "DELETE");
        }
        request = match body {
            Body::Empty if *method == Method::GET || *method == Method::DELETE => request,
            Body::Empty => request
                .header(
                    reqwest::header::CONTENT_TYPE,
                    "application/x-www-form-urlencoded",
                )
                .header(reqwest::header::CONTENT_LENGTH, "0"),
            Body::Bare => request.header(reqwest::header::CONTENT_LENGTH, "0"),
            Body::Json(v) => request
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(v.to_string()),
            Body::Raw {
                content_type,
                bytes,
            } => request
                .header(reqwest::header::CONTENT_TYPE, content_type.as_str())
                .body(bytes.clone()),
        };
        request.send().await.map_err(Error::transport)
    }
}

fn body_of(data: Option<&Value>) -> Body<'_> {
    match data {
        None | Some(Value::Null) => Body::Empty,
        Some(v) => Body::Json(v),
    }
}

fn access_token(auth: &Auth) -> Option<String> {
    auth.tokens()
        .oauth2
        .as_ref()
        .and_then(|t| t.access_token())
        .map(str::to_owned)
}

/// axios: a 2xx body is `JSON.parse`d when it parses, else kept as a string.
async fn finish(response: reqwest::Response) -> Result<Value> {
    let status = response.status();
    let text = body_text(response).await?;
    if !status.is_success() {
        return Err(http_error(status, &text));
    }
    Ok(serde_json::from_str(&text).unwrap_or(Value::String(text)))
}

#[cfg(test)]
mod query_tests {
    use super::with_query;

    #[test]
    fn a_fragment_is_cut_before_the_params_like_axios() {
        let out = with_query("http://x/a?b=1#frag", &[("c", Some("2"))]);
        assert_eq!(out, "http://x/a?b=1&c=2");
    }

    #[test]
    fn no_params_left_keeps_the_url_as_it_is() {
        assert_eq!(with_query("http://x/a#f", &[]), "http://x/a#f");
        assert_eq!(with_query("http://x/a#f", &[("k", None)]), "http://x/a#f");
    }

    #[test]
    fn keys_are_encoded_too() {
        assert_eq!(
            with_query("http://x/a", &[("scorecard ids", Some("1"))]),
            "http://x/a?scorecard+ids=1"
        );
    }
}
