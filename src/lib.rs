//! Unofficial Rust client for Garmin Connect.
//!
//! Ported from the JavaScript library `garmin-connect` 1.6.2
//! (<https://github.com/Pythe1337N/garmin-connect>, MIT). Not affiliated with Garmin.
//! Work in progress.

pub mod auth;
pub use auth::LoginOutcome;
mod client;
pub use client::{
    Builder, Credentials, ExportFileType, GarminConnect, DEFAULT_REFRESH_DEADLINE,
    DEFAULT_REQUEST_TIMEOUT,
};
pub mod clock;
pub mod dates;
mod error;
mod ext_account;
mod ext_activities;
mod ext_wellness;
mod ext_write;
mod ext_write_activity;
mod ext_write_body;
mod ext_write_course;
mod ext_write_device;
pub use ext_write_body::WeightUnit;
mod ext_write_gear;
mod ext_write_goal;
mod ext_write_nutrition;
mod ext_write_sleep;
pub use ext_write_gear::{GearEdit, GearStatus, NewGear};
pub use ext_write_nutrition::{FoodLogEdit, FoodSource, Locale, MealFood, NewCustomFood, QuickAdd};
mod extensions;
pub mod http;
pub mod oauth1;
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
