//! OAuth1 HMAC-SHA1 signing, byte-identical to `oauth-1.0a` 2.2.6 as
//! `getOauthClient` in `dist/common/HttpClient.js:432` (garmin-connect 1.6.2) sets it up.
//!
//! Like `OAuth.prototype.authorize`, [`sign`] returns the OAuth parameters **merged with
//! the request's data and the URL's query parameters** (the JavaScript `mergeObject` writes
//! into the OAuth object), with `oauth_signature` last. [`OAuthParams::to_header`] keeps
//! only `oauth_*` keys; [`OAuthParams::to_query`] is `qs.stringify` of everything.

use crate::error::{Error, Result};
use base64::Engine as _;
use hmac::{Hmac, KeyInit, Mac};
use percent_encoding::{percent_decode_str, utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use rand::RngExt as _;
use sha1::Sha1;
use std::fmt::Write as _;

/// `encodeURIComponent` plus `oauth-1.0a`'s extra escapes for `! * ' ( )`:
/// everything except `A-Z a-z 0-9 - _ . ~`. `qs` (RFC 3986 format) uses the same set.
const ENCODE: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

const NONCE_CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
const NONCE_LENGTH: usize = 32;

/// A key and its secret: the consumer, or an `OAuth1` token.
#[derive(Clone, PartialEq, Eq)]
pub struct KeySecret {
    /// Public part.
    pub key: String,
    /// Secret part.
    pub secret: String,
}

impl std::fmt::Debug for KeySecret {
    /// Neither part is shown: an OAuth token's key is a credential too.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeySecret").finish_non_exhaustive()
    }
}

impl KeySecret {
    /// Build from string slices.
    #[must_use]
    pub fn new(key: &str, secret: &str) -> Self {
        Self {
            key: key.to_owned(),
            secret: secret.to_owned(),
        }
    }
}

/// One parameter value. A key repeated in the URL query becomes [`ParamValue::Many`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParamValue {
    /// A single value.
    One(String),
    /// Several values for one key, in the order they appeared.
    Many(Vec<String>),
}

/// The result of [`sign`]: parameters in the order `oauth-1.0a` puts them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OAuthParams(Vec<(String, ParamValue)>);

impl OAuthParams {
    /// Number of parameters.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// True when there are no parameters.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The value for `key`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&ParamValue> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// `oauth.toHeader(params).Authorization`: `oauth_*` keys sorted, values encoded.
    #[must_use]
    pub fn to_header(&self) -> String {
        let fields: Vec<String> = sorted(&self.0)
            .into_iter()
            .filter(|(k, _)| k.starts_with("oauth_"))
            .map(|(k, v)| {
                let v = match v {
                    ParamValue::One(s) => s.as_str(),
                    // never produced for oauth_* keys; join as JavaScript's String(array) would
                    ParamValue::Many(_) => "",
                };
                format!("{}=\"{}\"", encode(k), encode(v))
            })
            .collect();
        format!("OAuth {}", fields.join(", "))
    }

    /// `to_query` of the `oauth_*` parameters only: the signed request fields that travel in
    /// the body (see [`sign`]'s `data`) stay out of the query.
    #[must_use]
    pub fn to_oauth_query(&self) -> String {
        Self(
            self.0
                .iter()
                .filter(|(k, _)| k.starts_with("oauth_"))
                .cloned()
                .collect(),
        )
        .to_query()
    }

    /// `qs.stringify(params)`: insertion order, arrays as `key[0]=…&key[1]=…`.
    #[must_use]
    pub fn to_query(&self) -> String {
        let mut parts = Vec::new();
        for (k, v) in &self.0 {
            match v {
                ParamValue::One(s) => parts.push(format!("{}={}", encode(k), encode(s))),
                ParamValue::Many(list) => {
                    for (i, s) in list.iter().enumerate() {
                        parts.push(format!("{}={}", encode(&format!("{k}[{i}]")), encode(s)));
                    }
                }
            }
        }
        parts.join("&")
    }
}

/// Sign a request like `oauth.authorize({url, method, data}, token)`.
///
/// `data` are the request's form fields (empty for garmin-connect's own requests).
/// Production callers pass [`nonce()`] and [`timestamp()`].
pub fn sign(
    method: &str,
    url: &str,
    data: &[(String, String)],
    consumer: &KeySecret,
    token: Option<&KeySecret>,
    nonce: &str,
    timestamp: u64,
) -> Result<OAuthParams> {
    let mut params: Vec<(String, ParamValue)> = vec![
        (
            "oauth_consumer_key".into(),
            ParamValue::One(consumer.key.clone()),
        ),
        ("oauth_nonce".into(), ParamValue::One(nonce.to_owned())),
        (
            "oauth_signature_method".into(),
            ParamValue::One("HMAC-SHA1".into()),
        ),
        (
            "oauth_timestamp".into(),
            ParamValue::One(timestamp.to_string()),
        ),
        ("oauth_version".into(), ParamValue::One("1.0".into())),
    ];
    if let Some(t) = token {
        params.push(("oauth_token".into(), ParamValue::One(t.key.clone())));
    }
    // mergeObject(oauth_data, mergeObject(request.data, deParamUrl(url)))
    let mut extra: Vec<(String, ParamValue)> = data
        .iter()
        .map(|(k, v)| (k.clone(), ParamValue::One(v.clone())))
        .collect();
    for (k, v) in de_param_url(url)? {
        insert(&mut extra, k, v);
    }
    for (k, v) in extra {
        insert(&mut params, k, v);
    }

    let base = format!(
        "{}&{}&{}",
        method.to_uppercase(),
        encode(url.split('?').next().unwrap_or_default()),
        encode(&parameter_string(&params))
    );
    let key = signing_key(&consumer.secret, token.map(|t| t.secret.as_str()));
    let mut mac = Hmac::<Sha1>::new_from_slice(key.as_bytes())
        .unwrap_or_else(|_| unreachable!("HMAC accepts keys of any length"));
    mac.update(base.as_bytes());
    let signature = base64::engine::general_purpose::STANDARD.encode(mac.finalize().into_bytes());
    params.push(("oauth_signature".into(), ParamValue::One(signature)));
    Ok(OAuthParams(params))
}

/// A 32-character nonce from `[a-zA-Z0-9]`, like `OAuth.prototype.getNonce`.
#[must_use]
pub fn nonce() -> String {
    let mut rng = rand::rng();
    (0..NONCE_LENGTH)
        .map(|_| char::from(NONCE_CHARS[rng.random_range(0..NONCE_CHARS.len())]))
        .collect()
}

/// Seconds since the Unix epoch, like `OAuth.prototype.getTimeStamp`.
#[must_use]
pub fn timestamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

/// `encodeURIComponent` + `! * ' ( )`; also `qs`'s RFC 3986 encoder.
pub(crate) fn encode(s: &str) -> String {
    utf8_percent_encode(s, ENCODE).to_string()
}

/// `getSigningKey` with `last_ampersand` true (the default): always `consumer&token`.
fn signing_key(consumer_secret: &str, token_secret: Option<&str>) -> String {
    format!(
        "{}&{}",
        encode(consumer_secret),
        encode(token_secret.unwrap_or_default())
    )
}

/// JavaScript object assignment: an existing key keeps its position, its value is replaced.
fn insert(list: &mut Vec<(String, ParamValue)>, key: String, value: ParamValue) {
    match list.iter_mut().find(|(k, _)| *k == key) {
        Some(slot) => slot.1 = value,
        None => list.push((key, value)),
    }
}

/// `deParamUrl` / `deParam`: split on `&` and `=`, `decodeURIComponent` the value (not the
/// key). A repeated key whose first value is non-empty collects into an array; a repeated
/// key whose stored value is `""` (falsy in JavaScript) is overwritten instead.
fn de_param_url(url: &str) -> Result<Vec<(String, ParamValue)>> {
    let mut out: Vec<(String, ParamValue)> = Vec::new();
    let Some((_, query)) = url.split_once('?') else {
        return Ok(out);
    };
    // JavaScript's `url.split('?')[1]` stops at a second '?'.
    let query = query.split('?').next().unwrap_or_default();
    for item in query.split('&') {
        let mut parts = item.split('=');
        let key = parts.next().unwrap_or_default().to_owned();
        let raw = parts.next().unwrap_or_default();
        if !is_valid_escapes(raw) {
            return Err(Error::UriMalformed);
        }
        let value = percent_decode_str(raw)
            .decode_utf8()
            .map_err(|_| Error::UriMalformed)?
            .into_owned();
        let Some(i) = out.iter().position(|(k, _)| *k == key) else {
            out.push((key, ParamValue::One(value)));
            continue;
        };
        let slot = &mut out[i].1;
        *slot = match std::mem::replace(slot, ParamValue::One(String::new())) {
            ParamValue::One(first) if !first.is_empty() => ParamValue::Many(vec![first, value]),
            ParamValue::One(_) => ParamValue::One(value),
            ParamValue::Many(mut list) => {
                list.push(value);
                ParamValue::Many(list)
            }
        };
    }
    Ok(out)
}

/// `decodeURIComponent` throws on `%` not followed by two hex digits.
fn is_valid_escapes(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'%' {
            i += 1;
            continue;
        }
        let hex = |j: usize| b.get(j).is_some_and(u8::is_ascii_hexdigit);
        if !(hex(i + 1) && hex(i + 2)) {
            return false;
        }
        i += 3;
    }
    true
}

/// `getParameterString`: encode keys and values, sort keys, arrays sorted and repeated.
fn parameter_string(params: &[(String, ParamValue)]) -> String {
    let encoded: Vec<(String, ParamValue)> = params
        .iter()
        .map(|(k, v)| {
            let v = match v {
                ParamValue::One(s) => ParamValue::One(encode(s)),
                ParamValue::Many(list) => {
                    ParamValue::Many(list.iter().map(|s| encode(s)).collect())
                }
            };
            (encode(k), v)
        })
        .collect();
    let mut out = String::new();
    for (k, v) in sorted(&encoded) {
        match v {
            ParamValue::One(s) => {
                let _ = write!(out, "{k}={s}&");
            }
            ParamValue::Many(list) => {
                let mut list = list.clone();
                list.sort();
                for s in list {
                    let _ = write!(out, "{k}={s}&");
                }
            }
        }
    }
    out.pop();
    out
}

/// `sortObject`: keys in JavaScript's default sort order (UTF-16 code units). All keys
/// reaching here are ASCII or percent-encoded, where that equals byte order.
fn sorted(params: &[(String, ParamValue)]) -> Vec<(&String, &ParamValue)> {
    let mut v: Vec<(&String, &ParamValue)> = params.iter().map(|(k, v)| (k, v)).collect();
    v.sort_by(|a, b| a.0.cmp(b.0));
    v
}
