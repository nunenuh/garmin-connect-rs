//! OAuth1/OAuth2 tokens and the token files, ported from garmin-connect 1.6.2:
//! `GarminConnect.js:133-170` (`exportTokenToFile`, `loadTokenByFile`, `exportToken`,
//! `loadToken`), `utils.js` (file helpers) and `HttpClient.js:481` (`setOauth2TokenExpiresAt`).
//!
//! Tokens are kept as ordered JSON maps so every field Garmin sends survives a
//! load/save round trip, and files are written byte-identical to the JavaScript library.

use crate::error::{Error, Result};
use chrono::{DateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value};
use std::path::Path;

const OAUTH1_FILE: &str = "oauth1_token.json";
const OAUTH2_FILE: &str = "oauth2_token.json";

/// The `OAuth1` token: the parsed body of the `preauthorized` response.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OAuth1Token(Map<String, Value>);

impl std::fmt::Debug for OAuth1Token {
    /// The field names only: the values are secrets and must not reach a log.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OAuth1Token")
            .field("fields", &self.0.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl OAuth1Token {
    /// Wrap a JSON object.
    #[must_use]
    pub fn from_map(map: Map<String, Value>) -> Self {
        Self(map)
    }

    /// `oauth_token`.
    pub fn oauth_token(&self) -> Option<&str> {
        self.0.get("oauth_token").and_then(Value::as_str)
    }

    /// `oauth_token_secret`.
    pub fn oauth_token_secret(&self) -> Option<&str> {
        self.0.get("oauth_token_secret").and_then(Value::as_str)
    }

    /// All fields.
    #[must_use]
    pub fn as_map(&self) -> &Map<String, Value> {
        &self.0
    }
}

/// The `OAuth2` token: the `exchange` response plus four expiry fields.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OAuth2Token(Map<String, Value>);

impl std::fmt::Debug for OAuth2Token {
    /// The field names only: the values are secrets and must not reach a log.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OAuth2Token")
            .field("fields", &self.0.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl OAuth2Token {
    /// Wrap a JSON object as-is (for example one loaded from a file).
    #[must_use]
    pub fn from_map(map: Map<String, Value>) -> Self {
        Self(map)
    }

    /// `setOauth2TokenExpiresAt`: add `last_update_date`, `expires_date` (Luxon local ISO
    /// strings), `expires_at` and `refresh_token_expires_at` (seconds, fractional) at
    /// `now_ms` in time zone `tz`. JavaScript's `+` coercion is kept: a missing
    /// `expires_in` gives `"Invalid DateTime"` and `null`; a string one is an error.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "milliseconds and seconds as JavaScript numbers; `as` saturates, never wraps"
    )]
    pub fn from_exchange<Tz: TimeZone>(
        mut response: Map<String, Value>,
        now_ms: i64,
        tz: &Tz,
    ) -> Result<Self>
    where
        Tz::Offset: std::fmt::Display,
    {
        let now_s = now_ms as f64 / 1000.0;
        response.insert(
            "last_update_date".into(),
            Value::String(luxon_iso(now_ms, tz)),
        );
        let expires = js_add(now_s, response.get("expires_in"));
        let expires_date = match &expires {
            JsValue::Num(s) if s.is_finite() => luxon_iso((s * 1000.0).round() as i64, tz),
            JsValue::Num(_) => "Invalid DateTime".to_owned(),
            JsValue::Str(_) => return Err(Error::FromSecondsNotNumeric),
        };
        response.insert("expires_date".into(), Value::String(expires_date));
        response.insert("expires_at".into(), expires.into_json());
        let refresh = js_add(now_s, response.get("refresh_token_expires_in"));
        response.insert("refresh_token_expires_at".into(), refresh.into_json());
        Ok(Self(response))
    }

    /// [`OAuth2Token::from_exchange`] at the current time in the local time zone.
    pub fn from_exchange_now(response: Map<String, Value>) -> Result<Self> {
        Self::from_exchange(response, Utc::now().timestamp_millis(), &chrono::Local)
    }

    /// `access_token`.
    pub fn access_token(&self) -> Option<&str> {
        self.0.get("access_token").and_then(Value::as_str)
    }

    /// `expires_at` in seconds since the Unix epoch.
    pub fn expires_at(&self) -> Option<f64> {
        self.0.get("expires_at").and_then(Value::as_f64)
    }

    /// All fields.
    #[must_use]
    pub fn as_map(&self) -> &Map<String, Value> {
        &self.0
    }
}

/// The tokens a client holds. Mirrors `client.oauth1Token` / `client.oauth2Token`.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Tokens {
    /// `OAuth1` token, if logged in or loaded.
    pub oauth1: Option<OAuth1Token>,
    /// `OAuth2` token, if logged in or loaded.
    pub oauth2: Option<OAuth2Token>,
}

impl Tokens {
    /// Tokens from the two parts, either of which may be missing.
    #[must_use]
    pub const fn new(oauth1: Option<OAuth1Token>, oauth2: Option<OAuth2Token>) -> Self {
        Self { oauth1, oauth2 }
    }

    /// `exportTokenToFile(dir)`: create `dir` if it does not exist (not its parents), then
    /// write each token that is present. Files get mode `0600` on Unix (the original uses
    /// the process umask).
    pub fn export_to_dir(&self, dir: &Path) -> Result<()> {
        if !is_directory(dir) {
            std::fs::create_dir(dir).map_err(|e| Error::io(dir, e))?;
        }
        if let Some(t) = &self.oauth1 {
            write_private(&dir.join(OAUTH1_FILE), &to_json(t)?)?;
        }
        if let Some(t) = &self.oauth2 {
            write_private(&dir.join(OAUTH2_FILE), &to_json(t)?)?;
        }
        Ok(())
    }

    /// `loadTokenByFile(dir)`: read `oauth1_token.json`, then `oauth2_token.json`. Unlike the
    /// original, nothing is replaced unless both files are read: a failure leaves the tokens
    /// as they were, never an `OAuth1` token with the `OAuth2` token of another login.
    pub fn load_from_dir(&mut self, dir: &Path) -> Result<()> {
        if !is_directory(dir) {
            return Err(Error::DirectoryNotFound(dir.display().to_string()));
        }
        let oauth1 = read_json(&dir.join(OAUTH1_FILE))?;
        let oauth2 = read_json(&dir.join(OAUTH2_FILE))?;
        self.oauth1 = Some(oauth1);
        self.oauth2 = Some(oauth2);
        Ok(())
    }

    /// `exportToken()`: both tokens, or an error if either is missing.
    pub fn export(&self) -> Result<(OAuth1Token, OAuth2Token)> {
        match (&self.oauth1, &self.oauth2) {
            (Some(a), Some(b)) => Ok((a.clone(), b.clone())),
            _ => Err(Error::TokenNotFound),
        }
    }

    /// `loadToken(oauth1, oauth2)`.
    pub fn load(&mut self, oauth1: OAuth1Token, oauth2: OAuth2Token) {
        self.oauth1 = Some(oauth1);
        self.oauth2 = Some(oauth2);
    }
}

/// `checkIsDirectory`: exists and is a directory. A symlink to a directory counts (the
/// original rejects it, which breaks a token directory kept behind a link).
fn is_directory(p: &Path) -> bool {
    std::fs::metadata(p).is_ok_and(|m| m.is_dir())
}

fn to_json<T: Serialize>(t: &T) -> Result<String> {
    serde_json::to_string(t).map_err(Error::Json)
}

fn read_json<T: for<'de> Deserialize<'de>>(p: &Path) -> Result<T> {
    let text = std::fs::read_to_string(p).map_err(|e| Error::io(p, e))?;
    serde_json::from_str(&text).map_err(Error::Json)
}

/// Write the file so that no reader ever sees it half written or readable by others: the text
/// goes to a new file next to it, created with mode `0600`, and is renamed over the old one.
fn write_private(p: &Path, text: &str) -> Result<()> {
    use std::io::Write;
    let mut tmp = p.as_os_str().to_owned();
    tmp.push(format!(".{}.tmp", std::process::id()));
    let tmp = std::path::PathBuf::from(tmp);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let written = options
        .open(&tmp)
        .and_then(|mut file| {
            file.write_all(text.as_bytes())
                .and_then(|()| file.sync_all())
        })
        .and_then(|()| std::fs::rename(&tmp, p));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(Error::io(p, e));
    }
    Ok(())
}

/// Luxon's `DateTime.toLocal().toString()`: `YYYY-MM-DDTHH:mm:ss.SSS+HH:MM`.
fn luxon_iso<Tz: TimeZone>(ms: i64, tz: &Tz) -> String
where
    Tz::Offset: std::fmt::Display,
{
    match DateTime::<Utc>::from_timestamp_millis(ms) {
        Some(t) => t
            .with_timezone(tz)
            .format("%Y-%m-%dT%H:%M:%S%.3f%:z")
            .to_string(),
        None => "Invalid DateTime".to_owned(),
    }
}

/// The result of JavaScript's `number + value`.
enum JsValue {
    Num(f64),
    Str(String),
}

impl JsValue {
    /// As `JSON.stringify` writes it: NaN and infinities become `null`, whole numbers
    /// have no `.0`.
    #[allow(
        clippy::cast_possible_truncation,
        reason = "guarded: a whole number below 2^53 fits an i64"
    )]
    fn into_json(self) -> Value {
        match self {
            JsValue::Str(s) => Value::String(s),
            JsValue::Num(n) if !n.is_finite() => Value::Null,
            JsValue::Num(n) if n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0 => {
                Value::Number(Number::from(n as i64))
            }
            JsValue::Num(n) => Number::from_f64(n).map_or(Value::Null, Value::Number),
        }
    }
}

/// `now + value` with JavaScript coercion for what JSON can hold.
fn js_add(now: f64, value: Option<&Value>) -> JsValue {
    match value {
        None | Some(Value::Array(_) | Value::Object(_)) => JsValue::Num(f64::NAN),
        Some(Value::Null) => JsValue::Num(now),
        Some(Value::Bool(b)) => JsValue::Num(now + f64::from(u8::from(*b))),
        Some(Value::Number(n)) => JsValue::Num(now + n.as_f64().unwrap_or(f64::NAN)),
        Some(Value::String(s)) => JsValue::Str(format!("{}{s}", js_number_string(now))),
    }
}

/// `String(n)` for a finite, non-huge number (Rust's shortest round-trip form matches).
#[allow(
    clippy::cast_possible_truncation,
    reason = "a whole number written as an integer, as JavaScript does; `as` saturates"
)]
fn js_number_string(n: f64) -> String {
    if n.fract() == 0.0 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}
