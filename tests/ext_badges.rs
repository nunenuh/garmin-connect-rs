//! Badges and challenges (extensions). Paths confirmed against a real account
//! (`docs/endpoints.md`). The ad hoc `available` path answers 400, so only its history is read.

mod common;

use common::{served, served_empty, served_status};
use serde_json::json;

#[tokio::test]
async fn badges() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_earned_badges(),
        "/badge-service/badge/earned",
        None
    );
    check!(
        server,
        gc.get_available_badges(true),
        "/badge-service/badge/available",
        Some("showExclusiveBadge=true")
    );
    check!(
        server,
        gc.get_available_badges(false),
        "/badge-service/badge/available",
        Some("showExclusiveBadge=false")
    );
}

#[tokio::test]
async fn badge_challenges_are_paged_from_the_start_you_give() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_available_badge_challenges(1, 30),
        "/badgechallenge-service/badgeChallenge/available",
        Some("start=1&limit=30")
    );
    check!(
        server,
        gc.get_in_progress_badge_challenges(31, 10),
        "/badgechallenge-service/badgeChallenge/non-completed",
        Some("start=31&limit=10")
    );
    check!(
        server,
        gc.get_completed_badge_challenges(1, 5),
        "/badgechallenge-service/badgeChallenge/completed",
        Some("start=1&limit=5")
    );
}

#[tokio::test]
async fn virtual_and_ad_hoc_challenges() {
    let (server, gc) = served(json!({"ok": 1})).await;
    check!(
        server,
        gc.get_available_virtual_challenges(1, 30),
        "/badgechallenge-service/virtualChallenge/available",
        Some("start=1&limit=30")
    );
    check!(
        server,
        gc.get_in_progress_virtual_challenges(1, 30),
        "/badgechallenge-service/virtualChallenge/inProgress",
        Some("start=1&limit=30")
    );
    check!(
        server,
        gc.get_ad_hoc_challenge_history(),
        "/adhocchallenge-service/adHocChallenge/historical",
        None
    );
}

#[tokio::test]
async fn errors_name_the_method_and_an_empty_answer_is_an_empty_string() {
    let (_server, gc) = served_status(500, json!({"error": "boom"})).await;
    assert_eq!(
        gc.get_earned_badges().await.unwrap_err().to_string(),
        "Error in getEarnedBadges: ERROR: (500), Internal Server Error, {\"error\":\"boom\"}"
    );
    assert!(gc
        .get_in_progress_virtual_challenges(1, 1)
        .await
        .unwrap_err()
        .to_string()
        .starts_with("Error in getInProgressVirtualChallenges: "));
    let (_server, gc) = served_empty().await;
    assert_eq!(gc.get_earned_badges().await.unwrap(), json!(""));
}
