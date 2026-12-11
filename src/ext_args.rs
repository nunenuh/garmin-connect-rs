//! Argument checks shared by the extensions. Each failure is an `Error in <method>: <message>`
//! raised before any request is sent.

use crate::error::{Error, Result};
#[cfg(feature = "unverified-writes")]
use serde_json::Value;

/// An id Garmin hands out is positive: `0` is the missing id.
pub(crate) fn checked_id(method: &'static str, what: &'static str, id: u64) -> Result<()> {
    if id == 0 {
        return Err(Error::InMethod {
            method,
            message: format!("Missing {what}"),
        });
    }
    Ok(())
}

pub(crate) fn invalid(method: &'static str, message: &str) -> Error {
    Error::InMethod {
        method,
        message: message.to_owned(),
    }
}

#[cfg(feature = "unverified-writes")]
pub(crate) fn checked_object(
    method: &'static str,
    what: &'static str,
    value: &Value,
) -> Result<()> {
    match value {
        Value::Object(map) if !map.is_empty() => Ok(()),
        _ => Err(invalid(
            method,
            &format!("{what} must be a non-empty object"),
        )),
    }
}

#[cfg(feature = "unverified-writes")]
pub(crate) fn checked_name(method: &'static str, name: &str) -> Result<()> {
    if name.trim().is_empty() {
        return Err(invalid(method, "name must be a non-empty string"));
    }
    Ok(())
}

/// A uuid with or without dashes.
pub(crate) fn checked_uuid(method: &'static str, what: &'static str, value: &str) -> Result<()> {
    let bytes = value.as_bytes();
    let valid = match bytes.len() {
        32 => bytes.iter().all(u8::is_ascii_hexdigit),
        36 => bytes.iter().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                *b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        }),
        _ => false,
    };
    if valid {
        return Ok(());
    }
    Err(invalid(method, &format!("{what} must be a valid UUID")))
}
