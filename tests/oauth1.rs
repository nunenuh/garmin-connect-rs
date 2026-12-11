//! `OAuth1` signing must be byte-identical to `oauth-1.0a` 2.2.6 as garmin-connect 1.6.2 uses it.
//! Every expected value comes from tests/golden (recorded from the JavaScript library).

use garmin_connect::oauth1::{self, KeySecret, ParamValue};
use serde_json::Value;

fn read(name: &str) -> Value {
    let p = format!("{}/tests/golden/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn js_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(), // booleans and numbers stringify like JS
    }
}

fn key_secret(v: &Value) -> Option<KeySecret> {
    v.as_object()
        .map(|o| KeySecret::new(o["key"].as_str().unwrap(), o["secret"].as_str().unwrap()))
}

#[test]
fn every_recorded_vector_matches() {
    let golden = read("oauth1_vectors.json");
    let vectors = golden["vectors"].as_array().unwrap();
    assert!(vectors.len() >= 5);
    for v in vectors {
        let name = v["name"].as_str().unwrap();
        let req = &v["request"];
        let data: Vec<(String, String)> = req["data"]
            .as_object()
            .map(|o| {
                o.iter()
                    .map(|(k, val)| (k.clone(), js_string(val)))
                    .collect()
            })
            .unwrap_or_default();
        let consumer = key_secret(&v["consumer"]).unwrap();
        let token = key_secret(&v["token"]);
        let params = oauth1::sign(
            req["method"].as_str().unwrap(),
            req["url"].as_str().unwrap(),
            &data,
            &consumer,
            token.as_ref(),
            v["nonce"].as_str().unwrap(),
            v["timestamp"].as_u64().unwrap(),
        )
        .unwrap_or_else(|e| panic!("{name}: {e}"));

        let expected = v["authorize"].as_object().unwrap();
        assert_eq!(params.len(), expected.len(), "{name}: number of params");
        for (k, want) in expected {
            let got = params
                .get(k)
                .unwrap_or_else(|| panic!("{name}: missing {k}"));
            let got = match got {
                ParamValue::One(s) => Value::String(s.clone()),
                ParamValue::Many(list) => {
                    Value::Array(list.iter().cloned().map(Value::String).collect())
                }
            };
            let want = match want {
                Value::Array(a) => {
                    Value::Array(a.iter().map(|x| Value::String(js_string(x))).collect())
                }
                other => Value::String(js_string(other)),
            };
            assert_eq!(got, want, "{name}: param {k}");
        }
        assert_eq!(
            params.to_header(),
            v["header"].as_str().unwrap(),
            "{name}: header"
        );
        assert_eq!(
            params.to_query(),
            v["query"].as_str().unwrap(),
            "{name}: query"
        );
    }
}

fn header<'a>(req: &'a Value, name: &str) -> &'a str {
    req["headers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h[0].as_str().unwrap().eq_ignore_ascii_case(name))
        .and_then(|h| h[1].as_str())
        .unwrap()
}

fn header_param(h: &str, key: &str) -> String {
    let start = h.find(&format!("{key}=\"")).unwrap() + key.len() + 2;
    h[start..].split('"').next().unwrap().to_string()
}

#[test]
fn preauthorized_header_in_login_capture_matches() {
    let login = read("login_ok.json");
    let req = &login["requests"][4];
    let recorded = header(req, "authorization");
    let params = oauth1::sign(
        "GET",
        req["url"].as_str().unwrap(),
        &[],
        &KeySecret::new("CK", "CS"),
        None,
        &header_param(recorded, "oauth_nonce"),
        header_param(recorded, "oauth_timestamp").parse().unwrap(),
    )
    .unwrap();
    assert_eq!(params.to_header(), recorded);
}

#[test]
fn exchange_query_in_login_capture_matches() {
    let login = read("login_ok.json");
    let req = &login["requests"][5];
    let url = req["url"].as_str().unwrap();
    let (base, recorded_query) = url.split_once('?').unwrap();
    let q: Vec<(String, String)> = req["query"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p[0].as_str().unwrap().to_string(),
                p[1].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let find = |k: &str| q.iter().find(|(key, _)| key == k).unwrap().1.clone();
    let params = oauth1::sign(
        "POST",
        base,
        &[],
        &KeySecret::new("CK", "CS"),
        Some(&KeySecret::new("OT1", "OS1")),
        &find("oauth_nonce"),
        find("oauth_timestamp").parse().unwrap(),
    )
    .unwrap();
    assert_eq!(params.to_query(), recorded_query);
}

#[test]
fn nonce_is_32_alphanumeric_characters() {
    let n = oauth1::nonce();
    assert_eq!(n.len(), 32);
    assert!(n.chars().all(|c| c.is_ascii_alphanumeric()));
    assert_ne!(n, oauth1::nonce());
}

#[test]
fn timestamp_is_whole_seconds_now() {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let t = oauth1::timestamp();
    assert!(t.abs_diff(now) <= 2);
}

#[test]
fn malformed_percent_in_url_is_an_error_like_decode_uri_component() {
    let err = oauth1::sign(
        "GET",
        "https://x/a?b=%E0%A4%A",
        &[],
        &KeySecret::new("CK", "CS"),
        None,
        "n",
        1,
    )
    .unwrap_err();
    assert_eq!(err.to_string(), "URIError: URI malformed");
}
