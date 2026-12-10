//! Log in once and save the tokens, or reuse saved tokens, then print the display name.
//!
//! ```sh
//! GARMIN_EMAIL=me@example.com GARMIN_PASSWORD='…' GARMIN_TOKEN_DIR=./tokens \
//!     cargo run --example login
//! ```
//!
//! With tokens already in `GARMIN_TOKEN_DIR` it skips the login. It never prints tokens.

use garmin_connect::{Credentials, GarminConnect};
use std::path::PathBuf;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let email = std::env::var("GARMIN_EMAIL").unwrap_or_default();
    let password = std::env::var("GARMIN_PASSWORD").unwrap_or_default();
    let dir = PathBuf::from(std::env::var("GARMIN_TOKEN_DIR").unwrap_or_else(|_| "tokens".into()));

    let gc = GarminConnect::new(Credentials::new(email, password), "garmin.com")?;
    if gc.load_token_by_file(&dir).await.is_ok() {
        eprintln!("loaded tokens from {}", dir.display());
    } else {
        eprintln!("logging in…");
        gc.login().await?;
    }
    let profile = gc.get_user_profile().await?;
    println!("display name: {}", profile["displayName"]);
    // Write back: a refresh during the request may have renewed the OAuth2 token.
    gc.export_token_to_file(&dir).await?;
    eprintln!("tokens saved to {} (mode 0600)", dir.display());
    Ok(())
}
