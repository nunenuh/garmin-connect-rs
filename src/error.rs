//! Error type shared by the crate. Keeps the original error texts from
//! `dist/common/HttpClient.js` and `dist/garmin/GarminConnect.js` (garmin-connect 1.6.2).

/// Everything that can go wrong in this crate.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A `%` escape in a URL is not valid UTF-8, as `decodeURIComponent` rejects it.
    #[error("URIError: URI malformed")]
    UriMalformed,
}

/// Result with this crate's [`Error`].
pub type Result<T> = std::result::Result<T, Error>;
