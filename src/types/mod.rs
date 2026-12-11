//! Typed responses: serde structs for what the methods return, generated from the
//! original's TypeScript declarations (`tools/gen_types.mjs`, garmin-connect 1.6.2) and, for the
//! reads the original lacks (health and training metrics), from shapes recorded by a read-only
//! probe (`tools/gen_shapes.mjs`).
//!
//! The structs have the original's names (`IActivity`, `SleepData`, ...). Every field is
//! optional, so a response that lacks a declared field still loads; keys the declaration does
//! not know are kept in `extra`, so nothing is lost when a struct is written back. The two
//! lossy points are `null` (it reads as an absent field and is left out when written back) and
//! a field the declaration types as `unknown`, which stays a [`serde_json::Value`]. The
//! methods that return a [`serde_json::Value`] stay lossless; use them when that matters.

mod generated;
mod metrics;

pub use generated::*;
pub use metrics::*;
use serde_json::{Number, Value};

mod sealed {
    /// Keeps [`UnknownFields`](super::UnknownFields) to the types of this crate, so a method can
    /// be added to it later without breaking anyone.
    pub trait Sealed {}
}

/// How many keys, at any depth, the declaration did not know. Zero means every key of the
/// response is a declared field.
pub trait UnknownFields: sealed::Sealed {
    /// The number of keys that landed in an `extra` map, here and in every nested value.
    fn unknown_fields(&self) -> usize;
}

impl sealed::Sealed for Number {}
impl UnknownFields for Number {
    fn unknown_fields(&self) -> usize {
        0
    }
}
impl sealed::Sealed for String {}
impl UnknownFields for String {
    fn unknown_fields(&self) -> usize {
        0
    }
}
impl sealed::Sealed for bool {}
impl UnknownFields for bool {
    fn unknown_fields(&self) -> usize {
        0
    }
}
impl sealed::Sealed for Value {}
impl UnknownFields for Value {
    fn unknown_fields(&self) -> usize {
        0
    }
}
impl<T: UnknownFields> sealed::Sealed for Option<T> {}
impl<T: UnknownFields> UnknownFields for Option<T> {
    fn unknown_fields(&self) -> usize {
        self.as_ref().map_or(0, UnknownFields::unknown_fields)
    }
}
impl<T: UnknownFields> sealed::Sealed for Vec<T> {}
impl<T: UnknownFields> UnknownFields for Vec<T> {
    fn unknown_fields(&self) -> usize {
        self.iter().map(UnknownFields::unknown_fields).sum()
    }
}
impl<T: UnknownFields> sealed::Sealed for Box<T> {}
impl<T: UnknownFields> UnknownFields for Box<T> {
    fn unknown_fields(&self) -> usize {
        (**self).unknown_fields()
    }
}
