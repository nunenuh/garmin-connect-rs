//! Public facade. Ports `dist/garmin/GarminConnect.js` (garmin-connect 1.6.2).

use crate::clock::{Clock, SystemClock};
use crate::error::Result;
use crate::http::{self, FilePart, HttpClient};
use crate::token::{OAuth1Token, OAuth2Token};
use crate::urls::Urls;
use serde_json::Value;
use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// Default timeout for each HTTP request (the original has none).
pub const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(45);
/// Default upper bound on one token refresh (the original has none).
pub const DEFAULT_REFRESH_DEADLINE: Duration = Duration::from_secs(90);

/// Username and password for the Garmin SSO login. `Debug` never shows the password.
#[derive(Clone)]
pub struct Credentials {
    /// The Garmin account e-mail.
    pub username: String,
    /// The Garmin account password.
    pub password: String,
}

impl Credentials {
    /// New credentials.
    pub fn new(username: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            username: username.into(),
            password: password.into(),
        }
    }
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Credentials")
            .field("username", &self.username)
            .field("password", &"<redacted>")
            .finish()
    }
}

/// The Garmin Connect client: `new GarminConnect(credentials, domain)`.
///
/// ```no_run
/// # async fn run() -> garmin_connect::Result<()> {
/// use garmin_connect::{Credentials, GarminConnect};
///
/// let gc = GarminConnect::new(Credentials::new("me@example.com", "secret"), "garmin.com")?;
/// gc.login().await?;
/// gc.export_token_to_file("tokens".as_ref()).await?;
/// let profile = gc.get_user_profile().await?;
/// println!("{}", profile["displayName"]);
/// # Ok(()) }
/// ```
pub struct GarminConnect {
    credentials: Credentials,
    urls: Urls,
    client: HttpClient,
    request_timeout: Duration,
    refresh_deadline: Duration,
}

impl fmt::Debug for GarminConnect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GarminConnect")
            .field("credentials", &self.credentials)
            .field("urls", &self.urls)
            .finish_non_exhaustive()
    }
}

/// Options for [`GarminConnect`]. Start with [`GarminConnect::builder`].
pub struct Builder {
    credentials: Credentials,
    urls: Urls,
    clock: Arc<dyn Clock>,
    request_timeout: Duration,
    refresh_deadline: Duration,
}

impl Builder {
    /// The Garmin domain: `garmin.com` (default) or `garmin.cn`.
    pub fn domain(mut self, domain: &str) -> Self {
        self.urls = Urls::new(domain);
        self
    }

    /// Point the client at other hosts (a test server or a proxy): the SSO origin, the
    /// Connect API base and the Connect modern base. Keeps the consumer URL already set.
    pub fn base_urls(mut self, sso_origin: &str, connect_api: &str, connect_modern: &str) -> Self {
        let consumer = self.urls.oauth_consumer_url();
        self.urls = Urls::with_bases(sso_origin, connect_api, connect_modern)
            .with_oauth_consumer_url(&consumer);
        self
    }

    /// Where the OAuth consumer key and secret are fetched from.
    pub fn oauth_consumer_url(mut self, url: &str) -> Self {
        self.urls = self.urls.with_oauth_consumer_url(url);
        self
    }

    /// Timeout for each HTTP request (default 45 s).
    pub fn request_timeout(mut self, timeout: Duration) -> Self {
        self.request_timeout = timeout;
        self
    }

    /// Upper bound on one token refresh (default 90 s).
    pub fn refresh_deadline(mut self, deadline: Duration) -> Self {
        self.refresh_deadline = deadline;
        self
    }

    /// The source of nonces, timestamps and the current time (tests pin it).
    pub fn clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    /// Build the client. Fails only if the TLS backend cannot start.
    pub fn build(self) -> Result<GarminConnect> {
        let http = http::client(self.request_timeout)?;
        let client = HttpClient::new(http, self.urls.clone(), self.clock, self.refresh_deadline);
        Ok(GarminConnect {
            credentials: self.credentials,
            urls: self.urls,
            client,
            request_timeout: self.request_timeout,
            refresh_deadline: self.refresh_deadline,
        })
    }
}

impl GarminConnect {
    /// `new GarminConnect(credentials, domain)` with the default timeouts.
    pub fn new(credentials: Credentials, domain: &str) -> Result<Self> {
        Self::builder(credentials).domain(domain).build()
    }

    /// Options beyond the domain: timeouts, other hosts, a fixed clock.
    pub fn builder(credentials: Credentials) -> Builder {
        Builder {
            credentials,
            urls: Urls::default(),
            clock: Arc::new(SystemClock),
            request_timeout: DEFAULT_REQUEST_TIMEOUT,
            refresh_deadline: DEFAULT_REFRESH_DEADLINE,
        }
    }

    /// The stored credentials.
    pub fn credentials(&self) -> &Credentials {
        &self.credentials
    }

    /// The URLs this client calls.
    pub fn urls(&self) -> &Urls {
        &self.urls
    }

    /// Timeout for each HTTP request.
    pub fn request_timeout(&self) -> Duration {
        self.request_timeout
    }

    /// Upper bound on one token refresh.
    pub fn refresh_deadline(&self) -> Duration {
        self.refresh_deadline
    }

    /// `login()`: SSO login with the stored credentials, then OAuth1 → OAuth2.
    pub async fn login(&self) -> Result<()> {
        self.client
            .login(&self.credentials.username, &self.credentials.password)
            .await
    }

    /// `login(username, password)`: like the original, replaces the stored credentials
    /// when both are non-empty, then logs in with the stored ones.
    pub async fn login_with(&mut self, username: &str, password: &str) -> Result<()> {
        if !username.is_empty() && !password.is_empty() {
            self.credentials = Credentials::new(username, password);
        }
        self.login().await
    }

    /// `exportTokenToFile(dir)`: write `oauth1_token.json` and `oauth2_token.json`.
    pub async fn export_token_to_file(&self, dir: &Path) -> Result<()> {
        self.client.tokens().await.export_to_dir(dir)
    }

    /// `loadTokenByFile(dir)`: read the files `export_token_to_file` (or the JavaScript
    /// library) wrote.
    pub async fn load_token_by_file(&self, dir: &Path) -> Result<()> {
        self.client.load_tokens_from_dir(dir).await
    }

    /// `exportToken()`: both tokens, or `exportToken: Token not found`.
    pub async fn export_token(&self) -> Result<(OAuth1Token, OAuth2Token)> {
        self.client.tokens().await.export()
    }

    /// `loadToken(oauth1, oauth2)`.
    pub async fn load_token(&self, oauth1: OAuth1Token, oauth2: OAuth2Token) {
        self.client.load_tokens(oauth1, oauth2).await;
    }

    /// `getUserProfile()`: GET `userprofile-service/socialProfile`.
    pub async fn get_user_profile(&self) -> Result<Value> {
        self.client.get(&self.urls.user_profile()).await
    }

    /// `get(url)`: an authenticated GET; refreshes the token once on a 401.
    pub async fn get(&self, url: &str) -> Result<Value> {
        self.client.get(url).await
    }

    /// `get(url, { params })`: an authenticated GET with query parameters. `None` values
    /// are left out; the rest are encoded like axios and added to any query in `url`.
    pub async fn get_with_query(&self, url: &str, query: &[(&str, Option<&str>)]) -> Result<Value> {
        self.client.get_with_query(url, query).await
    }

    /// `get(url, { responseType: 'arraybuffer' })`: an authenticated GET returning bytes.
    pub async fn get_bytes(&self, url: &str) -> Result<Vec<u8>> {
        self.client.get_bytes(url).await
    }

    /// An authenticated `multipart/form-data` POST with one file, as the original's
    /// upload sends it.
    pub async fn post_multipart(&self, url: &str, part: &FilePart<'_>) -> Result<Value> {
        self.client.post_multipart(url, part).await
    }

    /// `post(url, data)`: an authenticated POST with a JSON body (or none).
    pub async fn post(&self, url: &str, data: Option<&Value>) -> Result<Value> {
        self.client.post(url, data).await
    }

    /// `put(url, data)`: an authenticated PUT with a JSON body (or none).
    pub async fn put(&self, url: &str, data: Option<&Value>) -> Result<Value> {
        self.client.put(url, data).await
    }

    /// `delete(url)`: a POST with `X-Http-Method-Override: DELETE`, as the original sends.
    pub async fn delete(&self, url: &str) -> Result<Value> {
        self.client.delete(url).await
    }
}
