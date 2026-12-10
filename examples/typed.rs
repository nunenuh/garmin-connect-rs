//! Read-only check of the typed responses against a real account: reads each thing the
//! account has and loads it as the struct the original's TypeScript declares.
//!
//! ```sh
//! GARMIN_EMAIL=me@example.com GARMIN_PASSWORD='…' GARMIN_TOKEN_DIR=./tokens \
//!     cargo run --example typed
//! ```
//!
//! It never writes anything. It prints only `ok` or, for a response that does not fit its
//! struct, the type and the path of the mismatch (never a value), and the names (never the
//! values) of the top-level keys the declaration does not know.

use garmin_connect::types::UnknownFields;
use garmin_connect::{Credentials, Error, GarminConnect};
use serde::Serialize;
use std::path::PathBuf;

fn report<T: Serialize + UnknownFields>(
    name: &str,
    got: Result<T, Error>,
    extras: impl Fn(&T) -> Vec<String>,
) {
    match got {
        Ok(t) => {
            let mut names = extras(&t);
            names.sort();
            names.truncate(12);
            println!(
                "{name}: ok, {} unknown keys{}",
                t.unknown_fields(),
                if names.is_empty() {
                    String::new()
                } else {
                    format!(" (top level: {})", names.join(", "))
                }
            );
        }
        Err(Error::Typed { ty, path, .. }) => println!("{name}: MISMATCH {ty} at {path}"),
        Err(e) => println!(
            "{name}: request failed: {}",
            e.to_string().chars().take(90).collect::<String>()
        ),
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let env = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let tokens = PathBuf::from(env("GARMIN_TOKEN_DIR").unwrap_or_else(|| "tokens".into()));

    let mut gc = GarminConnect::new(Credentials::new("", ""), "garmin.com")?;
    if gc.load_token_by_file(&tokens).await.is_err() {
        let (Some(email), Some(password)) = (env("GARMIN_EMAIL"), env("GARMIN_PASSWORD")) else {
            eprintln!(
                "no tokens in {}; set GARMIN_EMAIL and GARMIN_PASSWORD",
                tokens.display()
            );
            std::process::exit(2);
        };
        gc.login_with(&email, &password).await?;
    }

    let keys =
        |m: &serde_json::Map<String, serde_json::Value>| m.keys().cloned().collect::<Vec<_>>();
    report(
        "get_user_settings",
        gc.get_user_settings_typed().await,
        |t| keys(&t.extra),
    );
    report("get_user_profile", gc.get_user_profile_typed().await, |t| {
        keys(&t.extra)
    });

    let list = gc.get_activities_typed(Some(0), Some(5), None, None).await;
    let first_id = list
        .as_ref()
        .ok()
        .and_then(|l| l.first())
        .and_then(|a| a.activity_id.as_ref())
        .and_then(|n| n.as_u64());
    report("get_activities(0, 5)", list, |l| {
        l.iter().flat_map(|a| keys(&a.extra)).collect()
    });
    if let Some(id) = first_id {
        report("get_activity", gc.get_activity_typed(id).await, |t| {
            keys(&t.extra)
        });
    }
    report(
        "get_workouts(0, 5)",
        gc.get_workouts_typed(Some(0), Some(5)).await,
        |l| l.iter().flat_map(|w| keys(&w.extra)).collect(),
    );
    report("get_sleep_data", gc.get_sleep_data_typed(None).await, |t| {
        keys(&t.extra)
    });
    report(
        "get_daily_weight_data",
        gc.get_daily_weight_data_typed(None).await,
        |t| keys(&t.extra),
    );
    report("get_heart_rate", gc.get_heart_rate_typed(None).await, |t| {
        keys(&t.extra)
    });
    report("get_golf_summary", gc.get_golf_summary_typed().await, |t| {
        keys(&t.extra)
    });

    gc.export_token_to_file(&tokens).await?;
    Ok(())
}
