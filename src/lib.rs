//! Unofficial Rust client for Garmin Connect.
//!
//! Ported from the JavaScript library `garmin-connect` 1.6.2
//! (<https://github.com/Pythe1337N/garmin-connect>, MIT). Not affiliated with Garmin.
//!
//! The client is [`GarminConnect`]; the 33 members of the original are methods on it, and the
//! extensions (reads, and with the `unverified-writes` feature, writes) sit beside them. The
//! modules `auth`, `dates`, `http`, `oauth1` and `sso` are public only so the tests and the
//! examples can reach the sign-in and request internals: they are hidden from the docs and are
//! not part of the stable API.
#![doc = include_str!("../docs/guide.md")]
#![cfg_attr(feature = "unverified-writes", doc = include_str!("../docs/guide_writes.md"))]

#[doc(hidden)]
pub mod auth;
pub use auth::LoginOutcome;
mod client;
pub use client::{
    Builder, Credentials, ExportFileType, GarminConnect, DEFAULT_REFRESH_DEADLINE,
    DEFAULT_REQUEST_TIMEOUT,
};
pub mod clock;
#[doc(hidden)]
pub mod dates;
mod error;
mod ext_account;
mod ext_activities;
mod ext_args;
mod ext_wellness;
#[cfg(feature = "unverified-writes")]
mod ext_write;
#[cfg(feature = "unverified-writes")]
mod ext_write_activity;
#[cfg(feature = "unverified-writes")]
mod ext_write_body;
#[cfg(feature = "unverified-writes")]
mod ext_write_course;
#[cfg(feature = "unverified-writes")]
mod ext_write_device;
#[cfg(feature = "unverified-writes")]
pub use ext_write_body::WeightUnit;
#[cfg(feature = "unverified-writes")]
mod ext_write_gear;
#[cfg(feature = "unverified-writes")]
mod ext_write_goal;
#[cfg(feature = "unverified-writes")]
mod ext_write_nutrition;
#[cfg(feature = "unverified-writes")]
mod ext_write_sleep;
#[cfg(feature = "unverified-writes")]
pub use ext_write_gear::{GearEdit, GearStatus, NewGear};
#[cfg(feature = "unverified-writes")]
pub use ext_write_nutrition::{FoodLogEdit, FoodSource, Locale, MealFood, NewCustomFood, QuickAdd};
mod extensions;
#[doc(hidden)]
pub mod http;
#[doc(hidden)]
pub mod oauth1;
#[doc(hidden)]
pub mod sso;
pub mod token;
mod typed_methods;
pub mod types;
mod urls;
mod workout;

pub use error::{Error, Result};
pub use ext_account::GoalStatus;
pub use ext_activities::ActivityFilters;
pub use ext_wellness::{DailyStat, StatsAggregation, WeeklyStat};
pub use http::FilePart;
pub use sso::MfaChallenge;
pub use urls::Urls;
pub use workout::{Running, Workout};
