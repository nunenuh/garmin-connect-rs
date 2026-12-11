//! Login and token exchange, ported from `login`, `fetchOauthConsumer`, `getOauth1Token`
//! and `exchange` in `dist/common/HttpClient.js:140-480` (garmin-connect 1.6.2).

use crate::clock::Clock;
use crate::error::{Error, Result};
use crate::http::send_text;
use crate::oauth1::{self, KeySecret};
use crate::sso::MfaChallenge;
use crate::token::{OAuth1Token, OAuth2Token, Tokens};
use crate::urls::Urls;
use serde_json::{Map, Value};
use std::sync::Arc;

/// The User-Agent of the Connect mobile app, sent on the OAuth requests (`HttpClient.js:65`).
const USER_AGENT_CONNECTMOBILE: &str = "com.garmin.android.apps.connectmobile";

/// What the first step of a two-step login came to.
#[derive(Debug)]
#[non_exhaustive]
pub enum LoginOutcome {
    /// Signed in; the tokens are set.
    LoggedIn,
    /// Garmin sent a code by email or SMS: pass it to `resume_login` with this challenge.
    MfaRequired(MfaChallenge),
}

/// Holds the consumer key and the tokens, like the original `HttpClient` instance.
pub struct Auth {
    http: reqwest::Client,
    urls: Urls,
    clock: Arc<dyn Clock>,
    consumer: Option<KeySecret>,
    tokens: Tokens,
}

impl Auth {
    /// A client with no tokens yet.
    pub fn new(http: reqwest::Client, urls: Urls, clock: Arc<dyn Clock>) -> Self {
        Self {
            http,
            urls,
            clock,
            consumer: None,
            tokens: Tokens::default(),
        }
    }

    /// The tokens held.
    #[must_use]
    pub fn tokens(&self) -> &Tokens {
        &self.tokens
    }

    /// The tokens held, to load or replace them.
    pub fn tokens_mut(&mut self) -> &mut Tokens {
        &mut self.tokens
    }

    /// `login`: always fetch the consumer, then ticket, `OAuth1` token, `OAuth2` exchange.
    pub async fn login(&mut self, username: &str, password: &str) -> Result<()> {
        self.fetch_oauth_consumer().await?;
        let ticket = crate::sso::login_ticket(&self.http, &self.urls, username, password).await?;
        self.finish_login(&ticket).await
    }

    /// `login`, in two steps for an account with MFA (extension): the same requests up to the
    /// sign-in answer; an MFA page is [`LoginOutcome::MfaRequired`] with the challenge, and
    /// no token is changed. Finish it with [`Auth::resume_login`].
    pub async fn start_login(&mut self, username: &str, password: &str) -> Result<LoginOutcome> {
        self.fetch_oauth_consumer().await?;
        match crate::sso::sign_in(&self.http, &self.urls, username, password).await? {
            crate::sso::SignIn::Ticket(ticket) => {
                self.finish_login(&ticket).await?;
                Ok(LoginOutcome::LoggedIn)
            }
            crate::sso::SignIn::MfaRequired(challenge) => Ok(LoginOutcome::MfaRequired(challenge)),
        }
    }

    /// Check the MFA code and finish the login (extension). The consumer is fetched when this
    /// client has not (the challenge may come from another process). A wrong code is
    /// [`Error::MfaCodeRejected`] and the challenge can be used again.
    pub async fn resume_login(&mut self, challenge: &mut MfaChallenge, code: &str) -> Result<()> {
        if self.consumer.is_none() {
            self.fetch_oauth_consumer().await?;
        }
        let ticket = crate::sso::verify_mfa(&self.http, &self.urls, challenge, code).await?;
        self.finish_login(&ticket).await
    }

    /// From the service ticket on: `OAuth1` token, then the `OAuth2` exchange.
    async fn finish_login(&mut self, ticket: &str) -> Result<()> {
        let oauth1 = self.get_oauth1_token(ticket).await?;
        self.exchange(&oauth1).await
    }

    /// `fetchOauthConsumer`. It uses axios's global instance in the original, so a failure
    /// is axios's own `Request failed with status code <n>`, not `ERROR: (…)`.
    pub async fn fetch_oauth_consumer(&mut self) -> Result<()> {
        let response = self
            .http
            .get(self.urls.oauth_consumer_url())
            .send()
            .await
            .map_err(Error::transport)?;
        let status = response.status();
        if !status.is_success() {
            return Err(Error::RequestFailed(status.as_u16()));
        }
        let body: Value = response.json().await.map_err(Error::transport)?;
        let field = |k: &str| match body.get(k) {
            Some(Value::String(s)) => s.clone(),
            Some(other) => other.to_string(),
            None => String::new(),
        };
        let (key, secret) = (field("consumer_key"), field("consumer_secret"));
        if key.is_empty() || secret.is_empty() {
            // an empty key would sign every request badly and fail later with a 401
            return Err(Error::NoOauthConsumer);
        }
        self.consumer = Some(KeySecret::new(&key, &secret));
        Ok(())
    }

    /// `getOauth1Token`: signed GET of `preauthorized`; the body is parsed like `qs.parse`.
    pub async fn get_oauth1_token(&mut self, ticket: &str) -> Result<OAuth1Token> {
        let consumer = self.consumer.clone().ok_or(Error::NoOauthConsumer)?;
        let query = [
            ("ticket", ticket.to_owned()),
            ("login-url", self.urls.garmin_sso_embed()),
            ("accepts-mfa-tokens", "true".to_owned()),
        ]
        .iter()
        .map(|(k, v)| format!("{}={}", oauth1::encode(k), oauth1::encode(v)))
        .collect::<Vec<_>>()
        .join("&");
        let url = format!("{}/preauthorized?{query}", self.urls.oauth_url());
        let params = oauth1::sign(
            "GET",
            &url,
            &[],
            &consumer,
            None,
            &self.clock.nonce(),
            self.clock.timestamp(),
        )?;
        let body = send_text(
            self.http
                .get(&url)
                .header(reqwest::header::AUTHORIZATION, params.to_header())
                .header(reqwest::header::USER_AGENT, USER_AGENT_CONNECTMOBILE),
        )
        .await?;
        let token = parse_oauth1_body(&body);
        self.tokens.oauth1 = Some(token.clone());
        Ok(token)
    }

    /// `exchange` as `login` uses it: the `OAuth2` token is cleared first, so a failure
    /// leaves none (pinned by the `login_exchange_500` capture).
    pub async fn exchange(&mut self, oauth1: &OAuth1Token) -> Result<()> {
        self.tokens.oauth2 = None;
        let token = self.exchange_request(oauth1).await?;
        self.tokens.oauth2 = Some(token);
        Ok(())
    }

    /// `refreshOauth2Token`: fetch the consumer if missing, then re-run the exchange with
    /// the stored `OAuth1` token. Intended difference: the `OAuth2` token is replaced only on
    /// success (the original clears it first), so a failed or abandoned refresh leaves the
    /// client able to try again.
    pub async fn refresh_oauth2_token(&mut self) -> Result<()> {
        if self.consumer.is_none() {
            self.fetch_oauth_consumer().await?;
        }
        let (Some(oauth1), Some(_)) = (self.tokens.oauth1.clone(), self.tokens.oauth2.as_ref())
        else {
            return Err(Error::NoTokens);
        };
        let token = self.exchange_request(&oauth1).await?;
        self.tokens.oauth2 = Some(token);
        Ok(())
    }

    /// The exchange request itself: signed POST to `exchange/user/2.0` with the OAuth
    /// params in the query string and no body. Changes no state.
    async fn exchange_request(&self, oauth1: &OAuth1Token) -> Result<OAuth2Token> {
        let consumer = self.consumer.clone().ok_or(Error::NoOauthConsumer)?;
        let token = KeySecret::new(
            oauth1.oauth_token().unwrap_or_default(),
            oauth1.oauth_token_secret().unwrap_or_default(),
        );
        let base = format!("{}/exchange/user/2.0", self.urls.oauth_url());
        // The `mfa_token` Garmin sent with the OAuth1 token goes in the body, and in the
        // signature, when there is one (garth's `exchange`); without it nothing changes.
        let mfa = oauth1
            .as_map()
            .get("mfa_token")
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty());
        let data: Vec<(String, String)> = mfa
            .map(|t| vec![("mfa_token".to_owned(), t.to_owned())])
            .unwrap_or_default();
        let params = oauth1::sign(
            "POST",
            &base,
            &data,
            &consumer,
            Some(&token),
            &self.clock.nonce(),
            self.clock.timestamp(),
        )?;
        let request = self
            .http
            .post(format!("{base}?{}", params.to_oauth_query()))
            .header(reqwest::header::USER_AGENT, USER_AGENT_CONNECTMOBILE)
            .header(
                reqwest::header::CONTENT_TYPE,
                "application/x-www-form-urlencoded",
            );
        let request = match mfa {
            Some(t) => request.body(format!("mfa_token={}", oauth1::encode(t))),
            None => request.header(reqwest::header::CONTENT_LENGTH, "0"),
        };
        let body = send_text(request).await?;
        let response: Map<String, Value> = serde_json::from_str(&body).map_err(Error::Json)?;
        let now = self.clock.now_ms();
        OAuth2Token::from_exchange(response, now, &self.clock.offset_at(now))
    }
}

/// `qs.parse` for the flat `a=b&c=d` bodies Garmin sends: `+` is a space, a bad `%`
/// escape stays as text, a key without `=` gets `""`, an empty key is dropped and a
/// repeated key becomes an array. (Bracket keys like `a[b]=c` are not nested.)
#[must_use]
pub fn parse_oauth1_body(body: &str) -> OAuth1Token {
    let decode = |s: &str| {
        let s = s.replace('+', " ");
        if s.contains('%') && !valid_escapes(&s) {
            return s;
        }
        percent_encoding::percent_decode_str(&s)
            .decode_utf8()
            .map_or_else(|_| s.clone(), std::borrow::Cow::into_owned)
    };
    let mut map: Map<String, Value> = Map::new();
    for part in body.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = part.split_once('=').unwrap_or((part, ""));
        let (k, v) = (decode(k), decode(v));
        if k.is_empty() {
            continue;
        }
        let entry = map.remove(&k);
        let value = match entry {
            None => Value::String(v),
            Some(Value::Array(mut list)) => {
                list.push(Value::String(v));
                Value::Array(list)
            }
            Some(first) => Value::Array(vec![first, Value::String(v)]),
        };
        map.insert(k, value);
    }
    OAuth1Token::from_map(map)
}

fn valid_escapes(s: &str) -> bool {
    let b = s.as_bytes();
    (0..b.len()).filter(|&i| b[i] == b'%').all(|i| {
        b.get(i + 1).is_some_and(u8::is_ascii_hexdigit)
            && b.get(i + 2).is_some_and(u8::is_ascii_hexdigit)
    })
}
