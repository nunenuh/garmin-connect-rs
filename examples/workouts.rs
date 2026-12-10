//! Check of the workout methods against a real account: list, then ONE round trip that
//! adds a clearly named test workout, reads it back, deletes it by the id the add
//! returned (never an id taken from a list) and confirms it is gone.
//!
//! ```sh
//! GARMIN_EMAIL=me@example.com GARMIN_PASSWORD='…' GARMIN_TOKEN_DIR=./tokens \
//!     cargo run --example workouts
//! ```
//!
//! It prints only counts, ids and pass/fail. If the delete fails it prints the id so the
//! test workout can be removed by hand.

use garmin_connect::{Credentials, GarminConnect};
use serde_json::Value;
use std::path::PathBuf;

const TEST_NAME: &str = "garmin-connect-rs TEST - delete me";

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

    let list = gc.get_workouts(Some(0), Some(5)).await?;
    println!(
        "get_workouts(0, 5): {} workouts",
        list.as_array().map_or(0, Vec::len)
    );

    let added = gc
        .add_running_workout(
            TEST_NAME,
            1000.0,
            "created by garmin-connect-rs, safe to delete",
        )
        .await?;
    let id = match &added["workoutId"] {
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        _ => {
            println!("add_running_workout: FAIL, no workoutId in the answer");
            std::process::exit(1);
        }
    };
    println!("add_running_workout: ok, workout id {id}");

    let detail = gc.get_workout_detail(&id).await?;
    let same_name = detail["workoutName"] == TEST_NAME;
    println!("get_workout_detail: name matches: {same_name}");

    let deleted = gc.delete_workout(&id).await;
    match &deleted {
        Ok(_) => println!("delete_workout: ok"),
        Err(e) => println!("delete_workout: FAIL ({e}); remove workout {id} by hand"),
    }

    let gone = gc.get_workout_detail(&id).await.is_err();
    println!("gone after delete: {gone}");

    gc.export_token_to_file(&tokens).await?;
    if same_name && deleted.is_ok() && gone {
        println!("round trip: PASS");
        Ok(())
    } else {
        println!("round trip: FAIL");
        std::process::exit(1);
    }
}
