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
    /// A token file or response is not the JSON expected.
    #[error("JSON: {0}")]
    Json(serde_json::Error),
}

impl Error {
    pub(crate) fn io(path: &Path, source: std::io::Error) -> Self {
        Self::Io {
            path: path.display().to_string(),
            source,
        }
    }
}

/// Result with this crate's [`Error`].
pub type Result<T> = std::result::Result<T, Error>;
