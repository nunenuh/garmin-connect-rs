//! Error type shared by the crate. Keeps the original error texts from
//! `dist/common/HttpClient.js` and `dist/garmin/GarminConnect.js` (garmin-connect 1.6.2).

use std::path::Path;

/// Everything that can go wrong in this crate.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A `%` escape in a URL is not valid UTF-8, as `decodeURIComponent` rejects it.
    #[error("URIError: URI malformed")]
    UriMalformed,
    /// `loadTokenByFile` on a path that is not a directory.
    #[error("loadTokenByFile: Directory not found: {0}")]
    DirectoryNotFound(String),
    /// `exportToken` without both tokens.
    #[error("exportToken: Token not found")]
    TokenNotFound,
    /// `getActivity` without an activity id: the original's falsy check throws this
    /// before any request is sent.
    #[error("Missing activityId")]
    MissingActivityId,
    /// A method that wraps whatever went wrong as `Error in <method>: <message>`.
    ///
    /// When the failure came from another [`Error`] (an HTTP error, [`Error::RateLimited`], ...),
    /// it is kept as the [`source`](std::error::Error::source), so a caller can still tell what
    /// happened; the text is the same either way.
    #[error("Error in {method}: {message}")]
    #[non_exhaustive]
    InMethod {
        /// The original method name, e.g. `getHeartRate`.
        method: &'static str,
        /// The wrapped error's text.
        message: String,
        /// The error that was wrapped, when there is one.
        #[source]
        source: Option<Box<Error>>,
    },
    /// A time zone name the platform does not know (`toLocaleString` throws a `RangeError`).
    #[error("Invalid time zone specified: {0}")]
    InvalidTimeZone(String),
    /// `getSteps` when the answer is not a list (the original's engine `TypeError`).
    #[error("days.find is not a function")]
    StepsNotAList,
    /// `getSteps` when the day is not in the answer.
    #[error("Can't find daily steps for this date.")]
    StepsNotFound,
    /// `getSleepData` when the answer is empty.
    #[error("Invalid or empty sleep data response.")]
    EmptySleepData,
    /// `getSleepDuration` when the answer lacks the sleep start or end.
    #[error("Invalid or missing sleep data for the specified date.")]
    MissingSleepTimes,
    /// `getDailyWeightData` when the answer is empty.
    #[error("Invalid or empty weight data response.")]
    EmptyWeightData,
    /// `getDailyWeightInPounds` when the answer has no numeric `totalAverage.weight`.
    #[error("Can't find valid daily weight for this date.")]
    NoDailyWeight,
    /// `getDailyHydration` when the answer is empty or `valueInML` is falsy (0 included).
    #[error("Invalid or empty hydration data response.")]
    EmptyHydrationData,
    /// `getGolfSummary` when the answer is empty.
    #[error("Invalid or empty golf summary data response.")]
    EmptyGolfSummary,
    /// `getGolfScorecard` when the answer is empty.
    #[error("Invalid or empty golf scorecard data response.")]
    EmptyGolfScorecard,
    /// A `*_typed` method got a response that does not fit the declared type.
    #[error("The response is not a {ty}: {path}: {message}")]
    Typed {
        /// The declared type's name, such as `Meals` or `Vec<ActivityGear>`.
        ty: String,
        /// Where in the response the mismatch is, such as `heartRateValues[0][0].heartrate`.
        path: String,
        /// What serde reports.
        message: String,
    },
    /// An extension that needs the profile's `displayName` found none.
    #[error("The profile has no displayName")]
    MissingDisplayName,
    /// An extension that needs the profile's `profileId` found none.
    #[error("The profile has no profileId")]
    MissingProfileId,
    /// `getWorkoutDetail` with an empty workout id.
    #[error("Missing workoutId")]
    MissingWorkoutId,
    /// `deleteWorkout` with an empty workout id (the original's text differs from the
    /// one `getWorkoutDetail` uses).
    #[error("Missing workout")]
    MissingWorkout,
    /// `downloadOriginalActivityData` with a type the original does not know.
    #[error("downloadOriginalActivityData - Invalid type: {0}")]
    InvalidDownloadType(String),
    /// `uploadActivity` with a format the original does not know.
    #[error("uploadActivity - Invalid format: {0}")]
    InvalidUploadFormat(String),
    /// Luxon's `fromSeconds` got a non-number (a string `expires_in`).
    #[error("fromSeconds requires a numerical input")]
    FromSecondsNotNumeric,
    /// Reading or writing a file failed. (The original shows Node's own message.)
    #[error("{path}: {source}")]
    Io {
        /// The file or directory.
        path: String,
        /// The OS error.
        source: std::io::Error,
    },
    /// The sign-in page had no CSRF token.
    #[error("login - csrf not found")]
    CsrfNotFound,
    /// The sign-in answer says the account is locked.
    #[error("login failed (AccountLocked), please open connect web page to unlock your account")]
    AccountLocked,
    /// Garmin asks to update the phone number before signing in.
    #[error("login failed (Update Phone number), please update your phone number, currently I don't know where to update it")]
    UpdatePhoneNumber,
    /// No ticket in the sign-in answer: wrong credentials (or an MFA page the check below
    /// did not recognise).
    #[error("login failed (Ticket not found or MFA), please check username and password")]
    TicketNotFound,
    /// The sign-in answered with an MFA page: Garmin wants a code it has sent by email or SMS.
    /// (Extension: the original ends this case in `TicketNotFound`.)
    #[error("login needs a multi-factor code (MFA); Garmin has sent one, use the two-step login")]
    MfaRequired,
    /// The multi-factor code was not accepted. The challenge is updated and can be tried again
    /// with a new code.
    #[error("the multi-factor code was not accepted; try again with a new code")]
    MfaCodeRejected,
    /// Garmin answered with a non-2xx status: `ERROR: (<status>), <statusText>, <body>`.
    #[error("{0}")]
    Http(String),
    /// A non-2xx answer to a request made outside the library's axios instance (the
    /// OAuth consumer fetch): axios's own message.
    #[error("Request failed with status code {0}")]
    RequestFailed(u16),
    /// `getOauth1Token` or `exchange` before the consumer was fetched.
    #[error("No OAUTH_CONSUMER")]
    NoOauthConsumer,
    /// `refreshOauth2Token` without both tokens.
    #[error("No Oauth2Token or Oauth1Token")]
    NoTokens,
    /// A 401 while the client holds no `OAuth2` token. (The original resolves such a call
    /// with `undefined`; this port reports it.)
    #[error("Garmin answered 401 and the client holds no OAuth2 token: log in first")]
    NotLoggedIn,
    /// Garmin answered 429 (or 427) and the retries ran out, or `Retry-After` asks for longer
    /// than a call waits. (Extension: the original reports the plain HTTP error.)
    #[error(
        "Garmin is rate limiting this client (HTTP {status}){}; slow down and try later",
        retry_after_secs.map_or_else(String::new, |s| format!(", retry after {s} s"))
    )]
    RateLimited {
        /// 429 or 427.
        status: u16,
        /// The `Retry-After` in seconds, when Garmin sent one.
        retry_after_secs: Option<u64>,
    },
    /// The token refresh did not finish within the refresh deadline.
    #[error("Garmin token refresh timed out after {0}ms")]
    RefreshTimeout(u128),
    /// Another request's refresh, which this request waited for, failed with this text.
    #[error("{0}")]
    RefreshFailed(String),
    /// The request could not be sent or the answer not read (network, timeout, TLS).
    #[error("transport: {0}")]
    Transport(#[source] TransportError),
    /// A token file or response is not the JSON expected.
    #[error("JSON: {0}")]
    Json(#[source] serde_json::Error),
}

/// Why a request could not be sent or its answer not read. The HTTP library behind it is not
/// part of this crate's API, and the request URL is left out of every text (it can hold a
/// sign-in ticket).
#[derive(Debug)]
pub struct TransportError {
    source: reqwest::Error,
}

impl TransportError {
    /// The request timed out.
    #[must_use]
    pub fn is_timeout(&self) -> bool {
        self.source.is_timeout()
    }

    /// The connection could not be made.
    #[must_use]
    pub fn is_connect(&self) -> bool {
        self.source.is_connect()
    }
}

impl std::fmt::Display for TransportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.source, f)
    }
}

impl std::error::Error for TransportError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.source.source()
    }
}

impl Error {
    pub(crate) fn transport(e: reqwest::Error) -> Self {
        Self::Transport(TransportError {
            source: e.without_url(),
        })
    }

    pub(crate) fn io(path: &Path, source: std::io::Error) -> Self {
        Self::Io {
            path: path.display().to_string(),
            source,
        }
    }
}

/// Result with this crate's [`Error`].
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// The error that an `Error in <method>: ...` wraps, when there is one (for example
    /// [`Error::RateLimited`] or [`Error::Http`]). `None` for any other error.
    #[must_use]
    pub fn cause(&self) -> Option<&Self> {
        match self {
            Self::InMethod { source, .. } => source.as_deref(),
            _ => None,
        }
    }

    /// Wrap `source` as `Error in <method>: <its text>`, keeping it as the source.
    pub(crate) fn wrapped(method: &'static str, source: Self) -> Self {
        Self::InMethod {
            method,
            message: source.to_string(),
            source: Some(Box::new(source)),
        }
    }

    /// `Error in <method>: <message>` for a failure that has no error behind it.
    pub(crate) fn in_method(method: &'static str, message: impl Into<String>) -> Self {
        Self::InMethod {
            method,
            message: message.into(),
            source: None,
        }
    }
}
