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
    let dir = PathBuf::from(std::env::var("GARMIN_TOKEN_DIR").unwrap_or_else(|_| "tokens".into()));
    let env = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());

    let mut gc = GarminConnect::new(Credentials::new("", ""), "garmin.com")?;
    if gc.load_token_by_file(&dir).await.is_ok() {
        eprintln!("loaded tokens from {}", dir.display());
    } else {
        // Only now are credentials needed; stop before any request if they are missing.
        let (Some(email), Some(password)) = (env("GARMIN_EMAIL"), env("GARMIN_PASSWORD")) else {
            eprintln!(
                "no tokens in {}; set GARMIN_EMAIL and GARMIN_PASSWORD to log in",
                dir.display()
            );
            std::process::exit(2);
        };
        eprintln!("logging in…");
        gc.login_with(&email, &password).await?;
    }
    let profile = gc.get_user_profile().await?;
    println!("display name: {}", profile["displayName"]);
    // Write back: a refresh during the request may have renewed the OAuth2 token.
    gc.export_token_to_file(&dir).await?;
    eprintln!("tokens saved to {} (mode 0600)", dir.display());
    Ok(())
}
