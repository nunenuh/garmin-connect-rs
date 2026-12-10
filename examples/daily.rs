//! Read-only check of the daily health methods against a real account: steps, sleep, sleep
//! duration, heart rate, weight, hydration and the golf summary, for today.
//!
//! ```sh
//! GARMIN_EMAIL=me@example.com GARMIN_PASSWORD='…' GARMIN_TOKEN_DIR=./tokens \
//!     cargo run --example daily
//! ```
//!
//! It never writes anything (no weight or hydration update). It prints only whether each call
//! worked, never a value: these are health data. A call can fail for a good reason, such as
//! no weigh-in today, and then it prints the original's error text.

use garmin_connect::{Credentials, GarminConnect};
use std::path::PathBuf;

fn show<T>(name: &str, got: garmin_connect::Result<T>) {
    match got {
        Ok(_) => println!("{name}: ok"),
        Err(e) => println!(
            "{name}: failed: {}",
            e.to_string().chars().take(100).collect::<String>()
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

    show("get_steps", gc.get_steps(None).await);
    show("get_sleep_data", gc.get_sleep_data(None).await);
    show("get_sleep_duration", gc.get_sleep_duration(None).await);
    show("get_heart_rate", gc.get_heart_rate(None).await);
    show(
        "get_daily_weight_data",
        gc.get_daily_weight_data(None).await,
    );
    show(
        "get_daily_weight_in_pounds",
        gc.get_daily_weight_in_pounds(None).await,
    );
    show("get_daily_hydration", gc.get_daily_hydration(None).await);
    show("get_golf_summary", gc.get_golf_summary().await);

    gc.export_token_to_file(&tokens).await?;
    Ok(())
}
