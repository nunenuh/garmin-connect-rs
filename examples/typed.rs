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

/// No top-level key names to list (the unknown-key count is still printed).
fn none<T>(_: &T) -> Vec<String> {
    Vec::new()
}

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
        .and_then(serde_json::Number::as_u64);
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

    // The health and training metrics (extensions): shapes recorded by examples/probe.rs.
    let day = Some(chrono::Utc::now() - chrono::Duration::days(2));
    report("get_hrv_data", gc.get_hrv_data_typed(day).await, none);
    report("get_stress_data", gc.get_stress_data_typed(day).await, none);
    report(
        "get_body_battery",
        gc.get_body_battery_typed(day, day).await,
        none,
    );
    report(
        "get_body_battery_events",
        gc.get_body_battery_events_typed(day).await,
        none,
    );
    report(
        "get_respiration_data",
        gc.get_respiration_data_typed(day).await,
        none,
    );
    report("get_spo2_data", gc.get_spo2_data_typed(day).await, none);
    report(
        "get_health_status",
        gc.get_health_status_typed(day).await,
        none,
    );
    report(
        "get_training_readiness",
        gc.get_training_readiness_typed(day).await,
        none,
    );
    report(
        "get_training_status",
        gc.get_training_status_typed(day).await,
        none,
    );
    report(
        "get_daily_training_status",
        gc.get_daily_training_status_typed(day).await,
        none,
    );
    report(
        "get_training_load_balance",
        gc.get_training_load_balance_typed(day).await,
        none,
    );
    report(
        "get_max_metrics_latest",
        gc.get_max_metrics_latest_typed(day).await,
        none,
    );
    report(
        "get_race_predictions",
        gc.get_race_predictions_typed().await,
        none,
    );
    let week_ago = chrono::Utc::now() - chrono::Duration::days(7);
    report(
        "get_endurance_score",
        gc.get_endurance_score_typed(week_ago, day).await,
        none,
    );
    report(
        "get_hill_score",
        gc.get_hill_score_typed(week_ago, day).await,
        none,
    );
    report("get_fitness_age", gc.get_fitness_age_typed(day).await, none);
    report(
        "get_heart_rate_zones",
        gc.get_heart_rate_zones_typed().await,
        none,
    );
    report("get_power_zones", gc.get_power_zones_typed().await, none);
    report("get_cycling_ftp", gc.get_cycling_ftp_typed().await, none);
    report(
        "get_lactate_threshold",
        gc.get_lactate_threshold_typed().await,
        none,
    );

    // The activity reads (extensions): the newest activity with GPS, the newest strength one.
    let recent = gc.get_activities(Some(0), Some(100), None, None).await?;
    let pick = |keep: &dyn Fn(&serde_json::Value) -> bool| {
        recent
            .as_array()
            .and_then(|l| l.iter().find(|a| keep(a)))
            .and_then(|a| a["activityId"].as_u64())
    };
    let gps = pick(&|a| !a["startLatitude"].is_null());
    let strength = pick(&|a| a["activityType"]["typeKey"] == "strength_training");
    let filters = garmin_connect::ActivityFilters::default();
    report(
        "search_activities",
        gc.search_activities_typed(0, 20, &filters).await,
        none,
    );
    report(
        "get_activity_types",
        gc.get_activity_types_typed().await,
        none,
    );
    report(
        "get_activity_event_types",
        gc.get_activity_event_types_typed().await,
        none,
    );
    if let Some(id) = gps {
        report(
            "get_adjacent_activities",
            gc.get_adjacent_activities_typed(id).await,
            none,
        );
        report(
            "get_activity_details",
            gc.get_activity_details_typed(id, Some(50), Some(50)).await,
            none,
        );
        report(
            "get_activity_polyline",
            gc.get_activity_polyline_typed(id, Some(50)).await,
            none,
        );
        report(
            "get_activity_splits",
            gc.get_activity_splits_typed(id).await,
            none,
        );
        report(
            "get_activity_typed_splits",
            gc.get_activity_typed_splits_typed(id).await,
            none,
        );
        report(
            "get_activity_laps",
            gc.get_activity_laps_typed(id).await,
            none,
        );
        report(
            "get_activity_split_summaries",
            gc.get_activity_split_summaries_typed(id).await,
            none,
        );
        report(
            "get_activity_hr_in_zones",
            gc.get_activity_hr_in_zones_typed(id).await,
            none,
        );
        report(
            "get_activity_power_in_zones",
            gc.get_activity_power_in_zones_typed(id).await,
            none,
        );
        report(
            "get_activity_weather",
            gc.get_activity_weather_typed(id).await,
            none,
        );
        report(
            "get_activity_gear",
            gc.get_activity_gear_typed(id).await,
            none,
        );
        report(
            "get_personal_records_for_activity",
            gc.get_personal_records_for_activity_typed(id).await,
            none,
        );
    }
    if let Some(id) = strength {
        report(
            "get_activity_exercise_sets",
            gc.get_activity_exercise_sets_typed(id).await,
            none,
        );
    }

    // The wellness reads (extensions).
    let from = chrono::Utc::now() - chrono::Duration::days(14);
    report(
        "get_user_summary",
        gc.get_user_summary_typed(day).await,
        none,
    );
    report("get_floors", gc.get_floors_typed(day).await, none);
    report(
        "get_daily_movement",
        gc.get_daily_movement_typed(day).await,
        none,
    );
    report(
        "get_daily_stats",
        gc.get_daily_stats_typed(garmin_connect::DailyStat::Steps, from, day)
            .await,
        none,
    );
    report(
        "get_weekly_stats",
        gc.get_weekly_stats_typed(garmin_connect::WeeklyStat::Steps, day, 4)
            .await,
        none,
    );
    report(
        "get_weekly_intensity_minutes",
        gc.get_weekly_intensity_minutes_typed(from, day).await,
        none,
    );
    report(
        "get_monthly_steps",
        gc.get_monthly_steps_typed(day, 3).await,
        none,
    );
    report(
        "get_sleep_stats",
        gc.get_sleep_stats_typed(from, day).await,
        none,
    );
    report(
        "get_sleep_scores",
        gc.get_sleep_scores_typed(from, day).await,
        none,
    );
    report(
        "get_weigh_ins",
        gc.get_weigh_ins_typed(from, day).await,
        none,
    );
    report(
        "get_body_composition",
        gc.get_body_composition_typed(from, day).await,
        none,
    );
    report(
        "get_latest_weight",
        gc.get_latest_weight_typed(day).await,
        none,
    );
    report(
        "get_blood_pressure",
        gc.get_blood_pressure_typed(from, day).await,
        none,
    );
    report(
        "get_lifetime_totals",
        gc.get_lifetime_totals_typed(&["distance", "duration"], true)
            .await,
        none,
    );
    report(
        "get_activity_stats",
        gc.get_activity_stats_typed(
            garmin_connect::StatsAggregation::Weekly,
            from,
            day,
            &["distance"],
            None,
            false,
        )
        .await,
        none,
    );
    report(
        "get_rhr_daily",
        gc.get_rhr_daily_typed(from, day).await,
        none,
    );

    // account objects (v0.9.0)
    let gear = gc.get_gear_list_typed().await;
    let gear_uuid = gear
        .as_ref()
        .ok()
        .and_then(|l| l.first())
        .and_then(|g| g.uuid.clone());
    report("get_gear_list", gear, none);
    if let Some(uuid) = gear_uuid {
        report("get_gear_stats", gc.get_gear_stats_typed(&uuid).await, none);
        report(
            "get_gear_activities",
            gc.get_gear_activities_typed(&uuid, 0, 5).await,
            none,
        );
    }
    report(
        "get_gear_defaults",
        gc.get_gear_defaults_typed().await,
        none,
    );
    let devices = gc.get_devices_typed().await;
    let device_id = devices
        .as_ref()
        .ok()
        .and_then(|l| l.first())
        .and_then(|d| d.device_id.as_ref())
        .and_then(serde_json::Number::as_u64);
    report("get_devices", devices, none);
    if let Some(id) = device_id {
        report("get_device", gc.get_device_typed(id).await, none);
        report(
            "get_device_settings",
            gc.get_device_settings_typed(id).await,
            none,
        );
        report(
            "get_device_sync_status",
            gc.get_device_sync_status_typed(id).await,
            none,
        );
    }
    report(
        "get_last_used_device",
        gc.get_last_used_device_typed().await,
        none,
    );
    report(
        "get_personal_records",
        gc.get_personal_records_typed().await,
        none,
    );
    report(
        "get_earned_badges",
        gc.get_earned_badges_typed().await,
        none,
    );
    report(
        "get_available_badges",
        gc.get_available_badges_typed(true).await,
        none,
    );
    report(
        "get_available_badge_challenges",
        gc.get_available_badge_challenges_typed(1, 30).await,
        none,
    );
    report(
        "get_available_virtual_challenges",
        gc.get_available_virtual_challenges_typed(1, 30).await,
        none,
    );
    report(
        "get_calendar_year",
        gc.get_calendar_year_typed(2026).await,
        none,
    );
    report(
        "get_calendar_month",
        gc.get_calendar_month_typed(2026, 11).await,
        none,
    );
    report(
        "get_calendar_week",
        gc.get_calendar_week_typed(2026, 11, 5, true).await,
        none,
    );
    report(
        "get_training_plans",
        gc.get_training_plans_typed(1, 10).await,
        none,
    );
    report("get_courses", gc.get_courses_typed().await, none);
    report(
        "get_menstrual_calendar",
        gc.get_menstrual_calendar_typed(from, day).await,
        none,
    );
    report("get_food_logs", gc.get_food_logs_typed(day).await, none);
    report("get_meals", gc.get_meals_typed(day).await, none);

    gc.export_token_to_file(&tokens).await?;
    Ok(())
}
