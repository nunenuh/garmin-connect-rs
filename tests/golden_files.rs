//! Pins the facts the golden captures established, so later steps can rely on them.

use serde_json::Value;

fn golden(name: &str) -> Value {
    let path = format!("{}/tests/golden/{name}.json", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn requests(v: &Value) -> &Vec<Value> {
    v["requests"].as_array().expect("requests array")
}

fn header<'a>(req: &'a Value, name: &str) -> Option<&'a str> {
    req["headers"]
        .as_array()?
        .iter()
        .find(|h| h[0].as_str().is_some_and(|k| k.eq_ignore_ascii_case(name)))
        .and_then(|h| h[1].as_str())
}

#[test]
fn login_sends_six_requests_in_order() {
    let v = golden("login_ok");
    let got: Vec<String> = requests(&v)
        .iter()
        .map(|r| {
            format!(
                "{} {}{}",
                r["method"].as_str().unwrap(),
                r["host"].as_str().unwrap(),
                r["path"].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            "GET thegarth.s3.amazonaws.com/oauth_consumer.json",
            "GET sso.garmin.com/sso/embed",
            "GET sso.garmin.com/sso/signin",
            "POST sso.garmin.com/sso/signin",
            "GET connectapi.garmin.com/oauth-service/oauth/preauthorized",
            "POST connectapi.garmin.com/oauth-service/oauth/exchange/user/2.0",
        ]
    );
}

#[test]
fn login_sends_no_cookies() {
    let v = golden("login_ok");
    assert!(requests(&v).iter().all(|r| header(r, "cookie").is_none()));
}

#[test]
fn signin_post_is_multipart() {
    let v = golden("login_ok");
    let post = &requests(&v)[3];
    assert!(header(post, "content-type")
        .unwrap()
        .starts_with("multipart/form-data; boundary="));
}

#[test]
fn failed_refresh_leaves_the_next_call_hanging_in_the_original() {
    let v = golden("get_401_refresh_fails");
    assert_eq!(v["result"]["second_call"], "error: no answer after 1500ms");
    assert_eq!(v["result"]["exchange_calls"], 1);
}

#[test]
fn spaced_lock_status_is_not_detected() {
    assert!(golden("login_account_locked_spaces").get("error").is_none());
    assert!(golden("login_account_locked")["error"]
        .as_str()
        .unwrap()
        .contains("AccountLocked"));
}

#[test]
fn oauth1_vectors_exist() {
    let path = format!(
        "{}/tests/golden/oauth1_vectors.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let v: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert!(v["vectors"].as_array().unwrap().len() >= 5);
}
