//! The fake Garmin server answers, and the client reaches it.

mod common;

#[tokio::test]
async fn fake_server_answers_404_for_unknown_path() {
    let server = common::fake_garmin().await;
    let res = reqwest::get(format!("{}/nothing", server.uri()))
        .await
        .expect("request to fake server");
    assert_eq!(res.status(), 404);
}
