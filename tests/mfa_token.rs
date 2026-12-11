//! The `OAuth1` `mfa_token` Garmin sends (because the login asks `accepts-mfa-tokens=true`):
//! it stays in the `OAuth1` token (so in the token files), and every `OAuth2` exchange sends it as
//! a form field, signed with the other OAuth parameters, as garth 0.4.46's `exchange` does. A
//! token without one exchanges exactly as before. Fake server only.

mod common;

use garmin_connect::oauth1::{self, KeySecret};
use garmin_connect::{Credentials, GarminConnect};
use serde_json::json;
use std::sync::Arc;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

async fn fake(preauthorized: &str) -> MockServer {
    let s = common::fake_garmin().await;
    Mock::given(method("GET"))
        .and(path("/oauth_consumer.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "consumer_key": "CK", "consumer_secret": "CS"
        })))
        .mount(&s)
        .await;
    let page = |title: &str, extra: &str| {
        ResponseTemplate::new(200).set_body_raw(
            format!("<html><head><title>{title}</title></head><body>{extra}</body></html>"),
            "text/html",
        )
    };
    Mock::given(method("GET"))
        .and(path("/sso/embed"))
        .respond_with(page("embed", ""))
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path("/sso/signin"))
        .respond_with(page("x", r#"<input name="_csrf" value="C" />"#))
        .mount(&s)
        .await;
    Mock::given(method("POST"))
        .and(path("/sso/signin"))
        .respond_with(page("Success", r#"embed?ticket=ST-1";"#))
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path("/oauth-service/oauth/preauthorized"))
        .respond_with(
            ResponseTemplate::new(200).set_body_raw(preauthorized.to_owned(), "text/plain"),
        )
        .mount(&s)
        .await;
    Mock::given(method("POST"))
        .and(path("/oauth-service/oauth/exchange/user/2.0"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "AT1", "refresh_token": "RT1",
            "expires_in": 3600, "refresh_token_expires_in": 7200
        })))
        .mount(&s)
        .await;
    s
}

fn client(server: &MockServer) -> GarminConnect {
    GarminConnect::builder(Credentials::new("u@example.com", "pw"))
        .base_urls(
            &server.uri(),
            &server.uri(),
            "https://connect.garmin.com/modern",
        )
        .oauth_consumer_url(&format!("{}/oauth_consumer.json", server.uri()))
        .clock(Arc::new(common::Frozen))
        .build()
        .unwrap()
}

fn exchanges(reqs: &[Request]) -> Vec<&Request> {
    reqs.iter()
        .filter(|r| r.url.path() == "/oauth-service/oauth/exchange/user/2.0")
        .collect()
}

const WITH_MFA: &str =
    "oauth_token=OT1&oauth_token_secret=OS1&mfa_token=MT-1%2B&mfa_expiration_timestamp=2030";

#[tokio::test]
async fn the_exchange_sends_the_mfa_token_as_a_signed_form_field() {
    let server = fake(WITH_MFA).await;
    let gc = client(&server);
    gc.login().await.unwrap();
    let reqs = server.received_requests().await.unwrap();
    let ex = exchanges(&reqs);
    assert_eq!(ex.len(), 1);
    let r = ex[0];
    assert_eq!(String::from_utf8_lossy(&r.body), "mfa_token=MT-1%2B");
    assert_eq!(
        r.headers.get("content-type").unwrap(),
        "application/x-www-form-urlencoded"
    );
    // the field is not in the query, and the signature covers it
    let query: Vec<(String, String)> = r
        .url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    assert!(
        query.iter().all(|(k, _)| k.starts_with("oauth_")),
        "{query:?}"
    );
    let got = &query
        .iter()
        .find(|(k, _)| k == "oauth_signature")
        .unwrap()
        .1;
    let url = format!("{}/oauth-service/oauth/exchange/user/2.0", server.uri());
    let want = oauth1::sign(
        "POST",
        &url,
        &[("mfa_token".into(), "MT-1+".into())],
        &KeySecret::new("CK", "CS"),
        Some(&KeySecret::new("OT1", "OS1")),
        "n",
        0,
    )
    .unwrap();
    let want_sig = want
        .to_query()
        .split('&')
        .find_map(|p| p.strip_prefix("oauth_signature=").map(str::to_owned))
        .unwrap();
    let want_sig = percent_encoding::percent_decode_str(&want_sig)
        .decode_utf8()
        .unwrap()
        .into_owned();
    assert_eq!(got, &want_sig);
}

#[tokio::test]
async fn a_token_without_an_mfa_token_exchanges_with_an_empty_body() {
    for pre in [
        "oauth_token=OT1&oauth_token_secret=OS1",
        "oauth_token=OT1&oauth_token_secret=OS1&mfa_token=",
    ] {
        let server = fake(pre).await;
        let gc = client(&server);
        gc.login().await.unwrap();
        let reqs = server.received_requests().await.unwrap();
        let r = exchanges(&reqs)[0];
        assert!(r.body.is_empty(), "{pre}");
        assert_eq!(r.headers.get("content-length").unwrap(), "0");
    }
}

#[tokio::test]
async fn the_mfa_token_is_kept_in_the_token_files_and_used_by_a_refresh() {
    let server = fake(WITH_MFA).await;
    let gc = client(&server);
    gc.login().await.unwrap();
    let dir = std::env::temp_dir().join(format!("mfa-token-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    gc.export_token_to_file(&dir).await.unwrap();
    let saved = std::fs::read_to_string(dir.join("oauth1_token.json")).unwrap();
    assert!(saved.contains(r#""mfa_token":"MT-1+""#), "{saved}");

    // a later process loads the files; its token expires and is refreshed (a 401 does it)
    let later = client(&server);
    later.load_token_by_file(&dir).await.unwrap();
    std::fs::remove_dir_all(&dir).ok();
    Mock::given(method("GET"))
        .and(path("/some/read"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({"error": "expired"})))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/some/read"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": 1})))
        .with_priority(2)
        .mount(&server)
        .await;
    let url = format!("{}/some/read", server.uri());
    assert_eq!(later.get(&url).await.unwrap(), json!({"ok": 1}));
    let reqs = server.received_requests().await.unwrap();
    let ex = exchanges(&reqs);
    assert_eq!(ex.len(), 2, "the login's and the refresh's");
    assert_eq!(String::from_utf8_lossy(&ex[1].body), "mfa_token=MT-1%2B");
}
