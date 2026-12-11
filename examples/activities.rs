//! Read-only check of the activity methods against a real account: user settings, the
//! activity count, the latest activities, one activity, and its original ZIP.
//!
//! ```sh
//! GARMIN_EMAIL=me@example.com GARMIN_PASSWORD='…' GARMIN_TOKEN_DIR=./tokens \
//!     GARMIN_DOWNLOAD_DIR=./downloads cargo run --example activities
//! ```
//!
//! It never uploads or deletes anything, and prints only counts, ids and sizes.

use garmin_connect::{Credentials, ExportFileType, GarminConnect};
use std::path::PathBuf;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let env = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let tokens = PathBuf::from(env("GARMIN_TOKEN_DIR").unwrap_or_else(|| "tokens".into()));
    let downloads = PathBuf::from(env("GARMIN_DOWNLOAD_DIR").unwrap_or_else(|| "downloads".into()));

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

    let settings = gc.get_user_settings().await?;
    println!(
        "get_user_settings: {} top-level fields",
        settings
            .as_object()
            .map_or(0, garmin_connect::serde_json::Map::len)
    );

    let count = gc.count_activities().await?;
    println!(
        "count_activities: {} entries",
        count.as_array().map_or(0, Vec::len)
    );

    let list = gc.get_activities(Some(0), Some(3), None, None).await?;
    let list = list.as_array().cloned().unwrap_or_default();
    println!("get_activities(0, 3): {} activities", list.len());
    let Some(id) = list.first().and_then(|a| a["activityId"].as_u64()) else {
        println!("no activity to read; done");
        return Ok(());
    };
    println!("latest activity id: {id}");

    let one = gc.get_activity(id).await?;
    println!(
        "get_activity: {} top-level fields",
        one.as_object()
            .map_or(0, garmin_connect::serde_json::Map::len)
    );

    gc.download_original_activity_data(id, &downloads, ExportFileType::Zip)
        .await?;
    let file = downloads.join(format!("{id}.zip"));
    let bytes = std::fs::read(&file)?;
    println!(
        "downloaded {} ({} bytes, starts with PK: {})",
        file.display(),
        bytes.len(),
        bytes.starts_with(b"PK")
    );

    gc.export_token_to_file(&tokens).await?;
    Ok(())
}
