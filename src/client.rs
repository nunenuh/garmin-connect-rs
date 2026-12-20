//! Public facade. Ports `dist/garmin/GarminConnect.js` (garmin-connect 1.6.2).

use crate::auth::LoginOutcome;
use crate::clock::{Clock, SystemClock};
use crate::dates;
use crate::error::{Error, Result};
use crate::http::{self, FilePart, HttpClient};
use crate::sso::MfaChallenge;
use crate::token::{OAuth1Token, OAuth2Token};
use crate::urls::Urls;
use crate::workout::{self, Running, Workout};
use chrono::{DateTime, TimeZone, Utc};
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
#[non_exhaustive]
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

/// The file type `downloadOriginalActivityData` fetches. The original defaults to
/// `zip` when no type is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExportFileType {
    /// `tcx`: the activity as TCX text.
    Tcx,
    /// `gpx`: the activity as GPX text.
    Gpx,
    /// `kml`: the activity as KML text.
    Kml,
    /// `zip`: the original file bytes.
    Zip,
}

impl ExportFileType {
    /// The type string, as the file extension and in the error text.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Tcx => "tcx",
            Self::Gpx => "gpx",
            Self::Kml => "kml",
            Self::Zip => "zip",
        }
    }
}

/// The original compares the type string exactly: `tcx`, `gpx`, `kml`, `zip`.
impl std::str::FromStr for ExportFileType {
    type Err = Error;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "tcx" => Ok(Self::Tcx),
            "gpx" => Ok(Self::Gpx),
            "kml" => Ok(Self::Kml),
            "zip" => Ok(Self::Zip),
            _ => Err(Error::InvalidDownloadType(s.to_owned())),
        }
    }
}

/// `checkIsDirectory`: exists and is a directory (a symlink to one counts)
/// (the original uses `lstat`).
fn is_directory(dir: &Path) -> bool {
    dir.metadata().is_ok_and(|m| m.is_dir())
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
    pub(crate) urls: Urls,
    pub(crate) client: HttpClient,
    pub(crate) clock: Arc<dyn Clock>,
    /// The profile's `displayName` and `profileId`, read once and kept until the tokens are
    /// replaced (`forget_profile`).
    pub(crate) display_name: tokio::sync::Mutex<Option<String>>,
    pub(crate) profile_id: tokio::sync::Mutex<Option<String>>,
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
#[must_use = "a Builder does nothing until `build` is called"]
pub struct Builder {
    credentials: Credentials,
    urls: Urls,
    clock: Arc<dyn Clock>,
    time_zone: Option<String>,
    request_timeout: Duration,
    refresh_deadline: Duration,
    rate_limit_retries: u32,
    rate_limit_backoff: Duration,
    session: Option<(String, String, String)>,
}

impl Builder {
    /// The Garmin domain: `garmin.com` (default) or `garmin.cn`. It replaces the hosts set by
    /// `base_urls`, and `base_urls` replaces it: the last call wins. The consumer URL is kept.
    pub fn domain(mut self, domain: &str) -> Self {
        let consumer = self.urls.oauth_consumer_url();
        self.urls = Urls::new(domain).with_oauth_consumer_url(&consumer);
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

    /// How many times an API request is retried after Garmin answers 429 or 427 (default 3;
    /// 0 turns it off). The sign-in, the MFA code check and the token refresh are never
    /// retried. When the retries run out the call fails with [`Error::RateLimited`].
    pub fn rate_limit_retries(mut self, retries: u32) -> Self {
        self.rate_limit_retries = retries;
        self
    }

    /// The first wait before a retry (default 1 s); it doubles each time, up to 30 s. A
    /// `Retry-After` header, when Garmin sends one, is used instead.
    pub fn rate_limit_backoff(mut self, backoff: Duration) -> Self {
        self.rate_limit_backoff = backoff;
        self
    }

    /// The source of nonces, timestamps and the current time (tests pin it).
    pub fn clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    /// The zone in which a date or an instant given to a method becomes a calendar day (an
    /// IANA name such as `"UTC"` or `"Asia/Jakarta"`). By default it is the process's zone, as
    /// the original library does, so a server's `TZ` decides which day a `DateTime<Utc>` is.
    /// Set it to make the day independent of the process. An unknown name fails in
    /// [`Builder::build`] with [`Error::InvalidTimeZone`].
    pub fn time_zone(mut self, name: &str) -> Self {
        self.time_zone = Some(name.to_owned());
        self
    }

    /// Build the client. Fails if the TLS backend cannot start or the time zone is unknown.
    pub fn build(mut self) -> Result<GarminConnect> {
        if let Some(name) = self.time_zone.take() {
            let zone: chrono_tz::Tz = name
                .parse()
                .map_err(|_| Error::InvalidTimeZone(name.clone()))?;
            self.clock = Arc::new(crate::clock::ZonedClock {
                inner: self.clock,
                zone,
            });
        }
        let http = http::client(self.request_timeout)?;
        let mut client = HttpClient::new(
            http,
            self.urls.clone(),
            self.clock.clone(),
            self.refresh_deadline,
        )
        .with_rate_limit(self.rate_limit_retries, self.rate_limit_backoff);
        let (display_name, profile_id) = match self.session {
            Some((token, name, id)) => {
                client.seed_access_token(&token);
                (Some(name), Some(id))
            }
            None => (None, None),
        };
        Ok(GarminConnect {
            credentials: self.credentials,
            urls: self.urls,
            client,
            clock: self.clock,
            display_name: tokio::sync::Mutex::new(display_name),
            profile_id: tokio::sync::Mutex::new(profile_id),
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
            time_zone: None,
            request_timeout: DEFAULT_REQUEST_TIMEOUT,
            refresh_deadline: DEFAULT_REFRESH_DEADLINE,
            rate_limit_retries: http::DEFAULT_RATE_LIMIT_RETRIES,
            rate_limit_backoff: http::DEFAULT_RATE_LIMIT_BACKOFF,
            session: None,
        }
    }

    /// Options for a client that starts from a session you already hold: the `OAuth2`
    /// access token, the account's `displayName` and its `profileId`. Requests carry exactly
    /// `Authorization: Bearer <access_token>`, and the methods keyed by the name or the id use
    /// these two and never read the profile first. There is no `OAuth1` token, so nothing
    /// refreshes: a 401 is returned as the error ([`Error::Http`]), with no extra request.
    /// Replacing the tokens (`load_token`, `login`) drops the name and the id with them.
    pub fn session_builder(access_token: &str, display_name: &str, profile_id: &str) -> Builder {
        let mut builder = Self::builder(Credentials::new(String::new(), String::new()));
        builder.session = Some((
            access_token.to_owned(),
            display_name.to_owned(),
            profile_id.to_owned(),
        ));
        builder
    }

    /// A client from a session you hold, with the default options:
    /// `session_builder(..).build()`.
    pub fn from_access_token(
        access_token: &str,
        display_name: &str,
        profile_id: &str,
    ) -> Result<Self> {
        Self::session_builder(access_token, display_name, profile_id).build()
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

    /// `login()`: SSO login with the stored credentials, then `OAuth1` → `OAuth2`.
    pub async fn login(&self) -> Result<()> {
        self.client
            .login(&self.credentials.username, &self.credentials.password)
            .await?;
        self.forget_profile().await;
        Ok(())
    }

    /// Drop the kept `displayName` and `profileId`: they belong to the account the tokens were
    /// for, so they are read again after the tokens are replaced. A token refresh keeps them.
    async fn forget_profile(&self) {
        *self.display_name.lock().await = None;
        *self.profile_id.lock().await = None;
    }

    /// The first step of a two-step login (extension): sign in with the stored credentials.
    /// An account with MFA answers [`LoginOutcome::MfaRequired`] with a challenge (Garmin has
    /// sent a code by email or SMS); no token is set until [`GarminConnect::resume_login`]
    /// accepts the code. Fake-server tested only: no MFA account has run it.
    pub async fn start_login(&self) -> Result<LoginOutcome> {
        let outcome = self
            .client
            .start_login(&self.credentials.username, &self.credentials.password)
            .await?;
        self.forget_profile().await;
        Ok(outcome)
    }

    /// The second step (extension): check `code` and finish the login. A wrong code is
    /// [`Error::MfaCodeRejected`] and `challenge` can be used again, also after saving it
    /// (`serde`) and loading it in a new process.
    pub async fn resume_login(&self, challenge: &mut MfaChallenge, code: &str) -> Result<()> {
        self.client.resume_login(challenge, code).await?;
        self.forget_profile().await;
        Ok(())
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
        self.client.load_tokens_from_dir(dir).await?;
        self.forget_profile().await;
        Ok(())
    }

    /// `exportToken()`: both tokens, or `exportToken: Token not found`.
    pub async fn export_token(&self) -> Result<(OAuth1Token, OAuth2Token)> {
        self.client.tokens().await.export()
    }

    /// `loadToken(oauth1, oauth2)`.
    pub async fn load_token(&self, oauth1: OAuth1Token, oauth2: OAuth2Token) {
        self.client.load_tokens(oauth1, oauth2).await;
        self.forget_profile().await;
    }

    /// `getUserProfile()`: GET `userprofile-service/socialProfile`.
    pub async fn get_user_profile(&self) -> Result<Value> {
        self.client.get(&self.urls.user_profile()).await
    }

    /// `getUserSettings()`: GET `userprofile-service/userprofile/user-settings/`
    /// (the original keeps the trailing slash).
    pub async fn get_user_settings(&self) -> Result<Value> {
        self.client.get(&self.urls.user_settings()).await
    }

    /// `getUserSettings()` at the address without the trailing slash:
    /// GET `userprofile-service/userprofile/user-settings`. Same answer; for a caller that
    /// must send this address (`get_user_settings` keeps the original's slash).
    pub async fn get_user_settings_no_slash(&self) -> Result<Value> {
        self.client
            .get(self.urls.user_settings().trim_end_matches('/'))
            .await
    }

    /// `getActivities(start, limit, activityType, subActivityType)`: GET the
    /// activities search with those params; values left `None` are not sent, the
    /// way axios drops `undefined`.
    pub async fn get_activities(
        &self,
        start: Option<i64>,
        limit: Option<i64>,
        activity_type: Option<&str>,
        sub_activity_type: Option<&str>,
    ) -> Result<Value> {
        let start = start.map(|v| v.to_string());
        let limit = limit.map(|v| v.to_string());
        let query = [
            ("start", start.as_deref()),
            ("limit", limit.as_deref()),
            ("activityType", activity_type),
            ("subActivityType", sub_activity_type),
        ];
        self.client
            .get_with_query(&self.urls.activities(), &query)
            .await
    }

    /// `getActivity({ activityId })`: GET one activity. `0` is rejected before any
    /// request (`Missing activityId`), like the original's falsy check.
    pub async fn get_activity(&self, activity_id: u64) -> Result<Value> {
        if activity_id == 0 {
            return Err(Error::MissingActivityId);
        }
        self.client
            .get(&format!("{}{activity_id}", self.urls.activity()))
            .await
    }

    /// `countActivities()`: GET the lifetime totals. `endDate` is today in the
    /// client's local time zone (`yyyy-MM-dd`), like the original's luxon
    /// `DateTime.now().toFormat('yyyy-MM-dd')`.
    pub async fn count_activities(&self) -> Result<Value> {
        let ms = self.clock.now_ms();
        let end_date = DateTime::from_timestamp_millis(ms)
            .map(|utc| {
                self.clock
                    .offset_at(ms)
                    .from_utc_datetime(&utc.naive_utc())
                    .format("%Y-%m-%d")
                    .to_string()
            })
            .unwrap_or_default();
        let query = [
            ("aggregation", Some("lifetime")),
            ("startDate", Some("1970-01-01")),
            ("endDate", Some(end_date.as_str())),
            ("metric", Some("duration")),
        ];
        self.client
            .get_with_query(&self.urls.stat_activities(), &query)
            .await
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

    /// `deleteActivity({ activityId })`: DELETE one activity, sent as the original
    /// sends it (a POST with `X-Http-Method-Override: DELETE`). `0` is rejected
    /// before any request (`Missing activityId`), like the original's falsy check.
    pub async fn delete_activity(&self, activity_id: u64) -> Result<()> {
        if activity_id == 0 {
            return Err(Error::MissingActivityId);
        }
        self.client
            .delete(&format!("{}{activity_id}", self.urls.activity()))
            .await
            .map(|_| ())
    }

    /// `getWorkouts(start, limit)`: GET the workout list. Values left `None` are not
    /// sent, the way axios drops `undefined`.
    pub async fn get_workouts(&self, start: Option<i64>, limit: Option<i64>) -> Result<Value> {
        let start = start.map(|v| v.to_string());
        let limit = limit.map(|v| v.to_string());
        let query = [("start", start.as_deref()), ("limit", limit.as_deref())];
        self.client
            .get_with_query(&self.urls.workouts(), &query)
            .await
    }

    /// `getWorkoutDetail({ workoutId })`: GET one workout. An empty id is rejected
    /// before any request (`Missing workoutId`); like the original's string id, `"0"` is
    /// a valid id.
    pub async fn get_workout_detail(&self, workout_id: &str) -> Result<Value> {
        if workout_id.is_empty() {
            return Err(Error::MissingWorkoutId);
        }
        self.client.get(&self.urls.workout(Some(workout_id))).await
    }

    /// `deleteWorkout({ workoutId })`: DELETE one workout, sent as the original sends
    /// it (a POST with `X-Http-Method-Override: DELETE`). An empty id is rejected
    /// before any request (`Missing workout`, a different text from the read's).
    pub async fn delete_workout(&self, workout_id: &str) -> Result<Value> {
        if workout_id.is_empty() {
            return Err(Error::MissingWorkout);
        }
        self.client
            .delete(&self.urls.workout(Some(workout_id)))
            .await
    }

    /// The calendar date (`YYYY-MM-DD`, local time) the original's date methods ask for;
    /// no date means now.
    pub(crate) fn date_string(&self, date: Option<DateTime<Utc>>) -> String {
        let ms = date.map_or_else(|| self.clock.now_ms(), |d| d.timestamp_millis());
        dates::to_date_string(self.clock.as_ref(), ms)
    }

    /// An instant inside the calendar day `day` (`YYYY-MM-DD`): noon of that day in the
    /// client's zone (the process's zone, or the one set with [`Builder::time_zone`]). Pass it
    /// to any date-taking method and that method reads exactly this day, whatever the zone:
    ///
    /// ```no_run
    /// # async fn run(gc: garmin_connect::GarminConnect) -> garmin_connect::Result<()> {
    /// let hrv = gc.get_hrv_data(Some(gc.day_instant("2025-12-09")?)).await?;
    /// # Ok(()) }
    /// ```
    ///
    /// For a method that sends a time of day (`add_weigh_in`, `update_weight`, the naps) the
    /// day is not enough: give it the instant of the entry.
    ///
    /// The text must be a real calendar date written as `YYYY-MM-DD`; anything else is
    /// `Error in dayInstant: ...`.
    pub fn day_instant(&self, day: &str) -> Result<DateTime<Utc>> {
        const METHOD: &str = "dayInstant";
        let bytes = day.as_bytes();
        let shaped = bytes.len() == 10
            && bytes.iter().enumerate().all(|(i, b)| match i {
                4 | 7 => *b == b'-',
                _ => b.is_ascii_digit(),
            });
        let date = shaped
            .then(|| chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").ok())
            .flatten()
            .ok_or_else(|| {
                Error::in_method(
                    METHOD,
                    format!("day must be a date as YYYY-MM-DD (got {day:?})"),
                )
            })?;
        let wall_ms = date
            .and_hms_opt(12, 0, 0)
            .map_or(0, |t| t.and_utc().timestamp_millis());
        DateTime::from_timestamp_millis(self.clock.local_to_ms(wall_ms))
            .ok_or_else(|| Error::in_method(METHOD, format!("day is out of range (got {day:?})")))
    }

    /// The wall clock of the client's local zone at `ms`, to the millisecond, without a zone
    /// (`YYYY-MM-DDTHH:MM:SS.mmm`): the zone `date_string` reads the day in.
    pub(crate) fn local_iso_23(&self, ms: i64) -> String {
        iso_23(ms + i64::from(self.clock.offset_at(ms).local_minus_utc()) * 1000)
    }

    /// `getSteps(date)`: the day's `totalSteps` (as the answer has it; `null` if absent).
    /// Errors are not wrapped: `Can't find daily steps for this date.` when the day is
    /// missing, and the original's `TypeError` text when the answer is not a list.
    pub async fn get_steps(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        let day = self.date_string(date);
        let url = format!("{}{day}/{day}", self.urls.daily_steps());
        let days = self.client.get(&url).await?;
        let Value::Array(days) = days else {
            return Err(Error::StepsNotAList);
        };
        days.iter()
            .find(|d| d["calendarDate"] == day)
            .map(|d| d["totalSteps"].clone())
            .ok_or(Error::StepsNotFound)
    }

    /// `getHeartRate(date)`: GET the day's heart rate. Any error is wrapped as
    /// `Error in getHeartRate: <message>`.
    pub async fn get_heart_rate(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        let day = self.date_string(date);
        self.client
            .get_with_query(
                &self.urls.daily_heart_rate(),
                &[("date", Some(day.as_str()))],
            )
            .await
            .map_err(|e| Error::wrapped("getHeartRate", e))
    }

    /// `getSleepData(date)`: GET the day's sleep. An empty (JavaScript-falsy) answer is
    /// `Invalid or empty sleep data response.`; every error is wrapped as
    /// `Error in getSleepData: <message>`.
    pub async fn get_sleep_data(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        let wrap = |e: Error| Error::wrapped("getSleepData", e);
        let day = self.date_string(date);
        let data = self
            .client
            .get_with_query(&self.urls.daily_sleep(), &[("date", Some(day.as_str()))])
            .await
            .map_err(wrap)?;
        if is_falsy(&data) {
            return Err(wrap(Error::EmptySleepData));
        }
        Ok(data)
    }

    /// `getSleepDuration(date)`: `{hours, minutes}` between the sleep start and end.
    /// A missing start or end (`undefined`) is an error; `null` passes and counts as 0.
    /// Errors are wrapped again, so a failed read is
    /// `Error in getSleepDuration: Error in getSleepData: <message>`.
    pub async fn get_sleep_duration(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        let wrap = |e: Error| Error::wrapped("getSleepDuration", e);
        let data = self.get_sleep_data(date).await.map_err(wrap)?;
        let times = data
            .get("dailySleepDTO")
            .and_then(|d| {
                Some((
                    d.get("sleepStartTimestampGMT")?,
                    d.get("sleepEndTimestampGMT")?,
                ))
            })
            .ok_or_else(|| wrap(Error::MissingSleepTimes))?;
        let (hours, minutes) =
            dates::calculate_time_difference(js_number(times.0), js_number(times.1));
        Ok(serde_json::json!({
            "hours": workout::number(hours),
            "minutes": workout::number(minutes),
        }))
    }

    /// `getDailyWeightData(date)`: GET the day view. An empty (JavaScript-falsy) answer is
    /// `Invalid or empty weight data response.`; every error is wrapped as
    /// `Error in getDailyWeightData: <message>`.
    pub async fn get_daily_weight_data(&self, date: Option<DateTime<Utc>>) -> Result<Value> {
        let wrap = |e: Error| Error::wrapped("getDailyWeightData", e);
        let day = self.date_string(date);
        let url = format!("{}/{day}", self.urls.daily_weight());
        let data = self.client.get(&url).await.map_err(wrap)?;
        if is_falsy(&data) {
            return Err(wrap(Error::EmptyWeightData));
        }
        Ok(data)
    }

    /// `getDailyWeightInPounds(date)`: `totalAverage.weight` (grams) in pounds, which
    /// is `grams / 453.592`. A missing or non-numeric weight is
    /// `Can't find valid daily weight for this date.`; a failed read keeps the
    /// `getDailyWeightData` wrapper.
    pub async fn get_daily_weight_in_pounds(&self, date: Option<DateTime<Utc>>) -> Result<f64> {
        let data = self.get_daily_weight_data(date).await?;
        data.get("totalAverage")
            .and_then(|t| t.get("weight"))
            .and_then(Value::as_f64)
            .map(|grams| grams / GRAMS_PER_POUND)
            .ok_or(Error::NoDailyWeight)
    }

    /// `updateWeight(date, lbs, timezone)`: POST the weight in pounds. `dateTimestamp` is
    /// `getLocalTimestamp(date, timezone)` and `gmtTimestamp` the first 23 characters of
    /// the ISO string. Every error, an unknown zone included (no request is sent then), is
    /// wrapped as `Error in updateWeight: <message>`. Unlike the original, the zone is
    /// required: there is no fall back to the process zone.
    pub async fn update_weight(
        &self,
        date: Option<DateTime<Utc>>,
        lbs: f64,
        timezone: &str,
    ) -> Result<Value> {
        let wrap = |e: Error| Error::wrapped("updateWeight", e);
        let ms = date.map_or_else(|| self.clock.now_ms(), |d| d.timestamp_millis());
        let local = dates::get_local_timestamp(self.clock.as_ref(), ms, timezone).map_err(wrap)?;
        let body = serde_json::json!({
            "dateTimestamp": local,
            "gmtTimestamp": iso_23(ms),
            "unitKey": "lbs",
            "value": workout::number(lbs),
        });
        self.client
            .post(&self.urls.update_weight(), Some(&body))
            .await
            .map_err(wrap)
    }

    /// `getDailyHydration(date)`: the day's `valueInML` in ounces (`ml * 0.033814`). A
    /// missing, zero or otherwise falsy `valueInML` is
    /// `Invalid or empty hydration data response.`; every error is wrapped as
    /// `Error in getDailyHydration: <message>`.
    pub async fn get_daily_hydration(&self, date: Option<DateTime<Utc>>) -> Result<f64> {
        let wrap = |e: Error| Error::wrapped("getDailyHydration", e);
        let day = self.date_string(date);
        let url = format!("{}/{day}", self.urls.daily_hydration());
        let data = self.client.get(&url).await.map_err(wrap)?;
        match data.get("valueInML").filter(|v| !is_falsy(v)) {
            Some(ml) => Ok(js_number(ml) * ML_TO_OUNCES),
            None => Err(wrap(Error::EmptyHydrationData)),
        }
    }

    /// `updateHydrationLogOunces(date, oz)`: read the profile for its `profileId`, then PUT
    /// `{calendarDate, valueInML, userProfileId, timestampLocal}`. The key is left out
    /// when the profile has no `profileId`, as `JSON.stringify` drops an undefined value.
    /// Every error, the profile read's included, is wrapped as
    /// `Error in updateHydrationLogOunces: <message>`.
    pub async fn update_hydration_log_ounces(
        &self,
        date: Option<DateTime<Utc>>,
        oz: f64,
    ) -> Result<Value> {
        let wrap = |e: Error| Error::wrapped("updateHydrationLogOunces", e);
        let ms = date.map_or_else(|| self.clock.now_ms(), |d| d.timestamp_millis());
        let profile = self.get_user_profile().await.map_err(wrap)?;
        let mut body = serde_json::Map::new();
        body.insert("calendarDate".into(), self.date_string(date).into());
        body.insert("valueInML".into(), workout::number(oz * OUNCES_TO_ML));
        if let Some(id) = profile.get("profileId") {
            body.insert("userProfileId".into(), id.clone());
        }
        // the same zone as `calendarDate`: Garmin files the entry by this stamp, not by the date
        body.insert("timestampLocal".into(), self.local_iso_23(ms).into());
        self.client
            .put(&self.urls.hydration_log(), Some(&Value::Object(body)))
            .await
            .map_err(wrap)
    }

    /// `getGolfSummary()`: the golf scorecard summaries. An empty (falsy) answer is
    /// `Invalid or empty golf summary data response.`; every error is wrapped as
    /// `Error in getGolfSummary: <message>`.
    pub async fn get_golf_summary(&self) -> Result<Value> {
        let wrap = |e: Error| Error::wrapped("getGolfSummary", e);
        let data = self
            .client
            .get(&self.urls.golf_scorecard_summary())
            .await
            .map_err(wrap)?;
        if is_falsy(&data) {
            return Err(wrap(Error::EmptyGolfSummary));
        }
        Ok(data)
    }

    /// `getGolfScorecard(id)`: GET the scorecard with `?scorecard-ids=<id>`. An empty
    /// answer is `Invalid or empty golf scorecard data response.`; every error is
    /// wrapped as `Error in getGolfScorecard: <message>`.
    pub async fn get_golf_scorecard(&self, scorecard_id: i64) -> Result<Value> {
        let wrap = |e: Error| Error::wrapped("getGolfScorecard", e);
        let id = scorecard_id.to_string();
        let data = self
            .client
            .get_with_query(
                &self.urls.golf_scorecard_detail(),
                &[("scorecard-ids", Some(id.as_str()))],
            )
            .await
            .map_err(wrap)?;
        if is_falsy(&data) {
            return Err(wrap(Error::EmptyGolfScorecard));
        }
        Ok(data)
    }

    /// `addWorkout(workout)`: POST the workout. A `Running` goes out as its template
    /// (an invalid one, as the original sends it, wrapped under `data`); a detail loses
    /// the server-owned keys. A missing description gets
    /// `Added by garmin-connect for Node.js`.
    pub async fn add_workout(&self, workout: &Workout) -> Result<Value> {
        let body = match workout {
            Workout::Running(r) => r.body(),
            Workout::Detail(d) => workout::detail_body(d),
        };
        self.client
            .post(&self.urls.workout(None), Some(&body))
            .await
    }

    /// `addRunningWorkout(name, meters, description)`: build a `Running` and add it.
    pub async fn add_running_workout(
        &self,
        name: &str,
        meters: f64,
        description: &str,
    ) -> Result<Value> {
        let mut running = Running::new();
        running.set_name(name);
        running.set_distance(meters);
        running.set_description(description);
        self.add_workout(&Workout::Running(running)).await
    }

    /// `downloadOriginalActivityData({ activityId }, dir, type)`: fetch the activity's
    /// original file and write `<dir>/<id>.<type>`. `Zip` (the original's default)
    /// is the exact bytes; the text types come back the way the original's `get`
    /// reads them, with a leading BOM dropped. A missing `dir` is created, one
    /// level, like the original's `mkdirSync`.
    pub async fn download_original_activity_data(
        &self,
        activity_id: u64,
        dir: &Path,
        file_type: ExportFileType,
    ) -> Result<()> {
        if activity_id == 0 {
            return Err(Error::MissingActivityId);
        }
        if !is_directory(dir) {
            std::fs::create_dir(dir).map_err(|source| Error::Io {
                path: dir.display().to_string(),
                source,
            })?;
        }
        let base = match file_type {
            ExportFileType::Tcx => self.urls.download_tcx(),
            ExportFileType::Gpx => self.urls.download_gpx(),
            ExportFileType::Kml => self.urls.download_kml(),
            ExportFileType::Zip => self.urls.download_zip(),
        };
        let url = format!("{base}{activity_id}");
        let bytes = match file_type {
            ExportFileType::Zip => self.client.get_bytes(&url).await?,
            ExportFileType::Tcx | ExportFileType::Gpx | ExportFileType::Kml => {
                self.client.get_text(&url).await?.into_bytes()
            }
        };
        let path = dir.join(format!("{activity_id}.{}", file_type.as_str()));
        std::fs::write(&path, bytes).map_err(|source| Error::Io {
            path: path.display().to_string(),
            source,
        })
    }

    /// `uploadActivity(file, format)`: upload a `fit`, `gpx` or `tcx` file. `None`
    /// is the original's default `fit`. The format check is the original's, quirks
    /// included: an explicit `""` detects the file extension — with its dot — and
    /// so always fails, and the error text shows the format as given. The URL keeps
    /// the given format's case (`upload/.GPX`). The part's `Content-Type` comes from
    /// the file name: `gpx` (any case) is `application/gpx+xml`, everything else
    /// `application/octet-stream`, like the original's mime lookup answers.
    pub async fn upload_activity(&self, file: &Path, format: Option<&str>) -> Result<Value> {
        let detected = match format {
            None => "fit".to_owned(),
            Some("") => file
                .extension()
                .map_or_else(String::new, |e| format!(".{}", e.to_string_lossy()))
                .to_lowercase(),
            Some(f) => f.to_lowercase(),
        };
        if !matches!(detected.as_str(), "tcx" | "gpx" | "fit") {
            return Err(Error::InvalidUploadFormat(
                format.unwrap_or_default().to_owned(),
            ));
        }
        let bytes = std::fs::read(file).map_err(|source| Error::Io {
            path: file.display().to_string(),
            source,
        })?;
        let filename = file.file_name().map_or_else(
            || file.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        let content_type = if filename.to_lowercase().ends_with(".gpx") {
            "application/gpx+xml"
        } else {
            "application/octet-stream"
        };
        let part = FilePart {
            field: "userfile",
            filename: &filename,
            content_type,
            bytes: &bytes,
        };
        let url = format!("{}.{}", self.urls.upload(), format.unwrap_or("fit"));
        self.client.post_multipart(&url, &part).await
    }
}

/// JavaScript truthiness of a decoded answer (`!value`): `null`, `false`, `0` and `""`
/// are falsy; objects and arrays never are.
fn is_falsy(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::Bool(b) => !b,
        Value::Number(n) => n.as_f64().is_none_or(|x| x == 0.0),
        Value::String(s) => s.is_empty(),
        _ => false,
    }
}

/// A JSON value as an arithmetic operand (`Number(v)`): numbers as they are, `null` and
/// `false` as 0, `true` as 1, a numeric string as its number (blank as 0), anything else
/// as `NaN`. Hex and the like, which JavaScript also reads, are not.
fn js_number(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::Null | Value::Bool(false) => 0.0,
        Value::Bool(true) => 1.0,
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                0.0
            } else if t.chars().all(|c| c.is_ascii_digit() || "+-.eE".contains(c)) {
                t.parse().unwrap_or(f64::NAN)
            } else {
                f64::NAN
            }
        }
        _ => f64::NAN,
    }
}

/// `HydrationUtils`' constants: millilitres to ounces, and ounces to millilitres.
const ML_TO_OUNCES: f64 = 0.033814;
const OUNCES_TO_ML: f64 = 29.5735;

/// `WeightUtils.gramsToPounds`' constant.
const GRAMS_PER_POUND: f64 = 453.592;

/// `date.toISOString().substring(0, 23)`: the UTC time to the millisecond, without the `Z`.
fn iso_23(ms: i64) -> String {
    DateTime::from_timestamp_millis(ms)
        .map(|t| t.format("%Y-%m-%dT%H:%M:%S%.3f").to_string())
        .unwrap_or_default()
}
