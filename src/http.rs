//! The HTTP client and the error format of `handleHttpError` (`dist/common/HttpClient.js:235`,
//! garmin-connect 1.6.2). The authenticated layer (Bearer header, refresh-on-401) comes
//! in step 08.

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

/// Send, and turn a non-2xx answer into the original's error. Returns the body text.
pub(crate) async fn send_text(request: reqwest::RequestBuilder) -> Result<String> {
    let response = request.send().await.map_err(Error::transport)?;
    let status = response.status();
    let text = response.text().await.map_err(Error::transport)?;
    if status.is_success() {
        Ok(text)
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
    Error::Http(format!(
        "ERROR: ({}), {}, {data}",
        status.as_u16(),
        status.canonical_reason().unwrap_or_default()
    ))
}
