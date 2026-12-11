//! Token types and token files, ported from garmin-connect 1.6.2:
//! `GarminConnect.js:133-170` (export/load) and `HttpClient.js:481` (setOauth2TokenExpiresAt).

use chrono::FixedOffset;
use garmin_connect::token::{OAuth1Token, OAuth2Token, Tokens};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

fn golden_path(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(rel)
}

#[allow(clippy::needless_pass_by_value, reason = "callers hand over a literal")]
fn map(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

#[test]
fn loads_files_written_by_the_javascript_library() {
    let mut t = Tokens::default();
    t.load_from_dir(&golden_path("export_token_files")).unwrap();
    let o1 = t.oauth1.as_ref().unwrap();
    let o2 = t.oauth2.as_ref().unwrap();
    assert_eq!(o1.oauth_token(), Some("OT1"));
    assert_eq!(o1.oauth_token_secret(), Some("OS1"));
    assert_eq!(o2.access_token(), Some("AT1"));
    assert_eq!(o2.expires_at(), Some(1765328400.0));
    assert_eq!(o2.as_map()["jti"], "j"); // unknown fields kept
}

#[test]
fn round_trip_writes_byte_identical_files() {
    let mut t = Tokens::default();
    t.load_from_dir(&golden_path("export_token_files")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("tokens");
    t.export_to_dir(&out).unwrap();
    for f in ["oauth1_token.json", "oauth2_token.json"] {
        assert_eq!(
            std::fs::read_to_string(out.join(f)).unwrap(),
            std::fs::read_to_string(golden_path("export_token_files").join(f)).unwrap(),
            "{f}"
        );
    }
}

#[test]
fn load_from_missing_dir_has_the_original_error_text() {
    let mut t = Tokens::default();
    let err = t.load_from_dir(Path::new("/no/such/dir")).unwrap_err();
    assert_eq!(
        err.to_string(),
        "loadTokenByFile: Directory not found: /no/such/dir"
    );
}

#[test]
fn load_from_a_file_path_is_directory_not_found() {
    let mut t = Tokens::default();
    let p = golden_path("login_ok.json");
    let err = t.load_from_dir(&p).unwrap_err();
    assert_eq!(
        err.to_string(),
        format!("loadTokenByFile: Directory not found: {}", p.display())
    );
}

#[test]
fn export_needs_both_tokens() {
    let t = Tokens::new(
        Some(OAuth1Token::from_map(map(
            serde_json::json!({"oauth_token": "OT1", "oauth_token_secret": "OS1"}),
        ))),
        None,
    );
    assert_eq!(
        t.export().unwrap_err().to_string(),
        "exportToken: Token not found"
    );
}

#[test]
fn export_to_dir_writes_only_the_tokens_present() {
    let t = Tokens::new(
        None,
        Some(OAuth2Token::from_map(map(
            serde_json::json!({"access_token": "AT1"}),
        ))),
    );
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("t");
    t.export_to_dir(&out).unwrap();
    assert!(!out.join("oauth1_token.json").exists());
    assert_eq!(
        std::fs::read_to_string(out.join("oauth2_token.json")).unwrap(),
        r#"{"access_token":"AT1"}"#
    );
}

#[test]
fn export_to_dir_does_not_create_missing_parents_like_mkdir_sync() {
    let t = Tokens::new(
        None,
        Some(OAuth2Token::from_map(map(
            serde_json::json!({"access_token": "AT1"}),
        ))),
    );
    let dir = tempfile::tempdir().unwrap();
    assert!(t.export_to_dir(&dir.path().join("a/b")).is_err());
}

#[test]
fn fractional_expires_at_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("oauth1_token.json"),
        r#"{"oauth_token":"OT1","oauth_token_secret":"OS1"}"#,
    )
    .unwrap();
    let o2 =
        r#"{"access_token":"AT1","expires_at":1765360000.123,"refresh_token_expires_at":null}"#;
    std::fs::write(dir.path().join("oauth2_token.json"), o2).unwrap();
    let mut t = Tokens::default();
    t.load_from_dir(dir.path()).unwrap();
    assert_eq!(
        t.oauth2.as_ref().unwrap().expires_at(),
        Some(1765360000.123)
    );
    let out = dir.path().join("out");
    t.export_to_dir(&out).unwrap();
    assert_eq!(
        std::fs::read_to_string(out.join("oauth2_token.json")).unwrap(),
        o2
    );
}

#[cfg(unix)]
#[test]
fn written_files_are_private() {
    use std::os::unix::fs::PermissionsExt;
    let mut t = Tokens::default();
    t.load_from_dir(&golden_path("export_token_files")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("t");
    t.export_to_dir(&out).unwrap();
    for f in ["oauth1_token.json", "oauth2_token.json"] {
        let mode = std::fs::metadata(out.join(f)).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "{f}");
    }
}

#[test]
fn load_then_export_returns_both_tokens() {
    let mut t = Tokens::default();
    let o1 = OAuth1Token::from_map(map(
        serde_json::json!({"oauth_token": "OT1", "oauth_token_secret": "OS1"}),
    ));
    let o2 = OAuth2Token::from_map(map(serde_json::json!({"access_token": "AT1"})));
    t.load(o1.clone(), o2.clone());
    assert_eq!(t.export().unwrap(), (o1, o2));
}

/// Every case recorded from the JavaScript library in two time zones and at two instants.
#[test]
fn expiry_fields_match_the_javascript_library() {
    let golden: Value =
        serde_json::from_str(&std::fs::read_to_string(golden_path("oauth2_expiry.json")).unwrap())
            .unwrap();
    let mut checked = 0;
    for run in golden["runs"].as_array().unwrap() {
        let offset = match run["tz"].as_str().unwrap() {
            "UTC" => FixedOffset::east_opt(0).unwrap(),
            "Asia/Makassar" => FixedOffset::east_opt(8 * 3600).unwrap(),
            other => panic!("unknown tz {other}"),
        };
        let now_ms = run["now_ms"].as_i64().unwrap();
        for case in run["cases"].as_array().unwrap() {
            let got = OAuth2Token::from_exchange(map(case["input"].clone()), now_ms, &offset);
            match (case.get("output"), case.get("error")) {
                (Some(want), _) => {
                    let got = got.unwrap_or_else(|e| panic!("{case}: {e}"));
                    assert_eq!(
                        serde_json::to_string(&got).unwrap(),
                        serde_json::to_string(want).unwrap(),
                        "{case}"
                    );
                }
                (None, Some(err)) => {
                    let e = got.unwrap_err().to_string();
                    assert_eq!(format!("Error: {e}"), err.as_str().unwrap(), "{case}");
                }
                _ => unreachable!(),
            }
            checked += 1;
        }
    }
    assert_eq!(checked, 20);
}

#[test]
fn debug_shows_field_names_and_never_the_values() {
    let o1 = OAuth1Token::from_map(map(
        serde_json::json!({"oauth_token": "SECRET-TOKEN", "oauth_token_secret": "SECRET-SECRET"}),
    ));
    let o2 = OAuth2Token::from_map(map(
        serde_json::json!({"access_token": "SECRET-ACCESS", "refresh_token": "SECRET-REFRESH"}),
    ));
    let t = Tokens::new(Some(o1.clone()), Some(o2.clone()));
    for text in [
        format!("{o1:?}"),
        format!("{o2:?}"),
        format!("{t:?}"),
        format!("{t:#?}"),
    ] {
        assert!(
            !text.contains("SECRET"),
            "a token value was printed: {text}"
        );
    }
    assert!(format!("{o1:?}").contains("oauth_token_secret"));
}

#[test]
fn a_failed_load_leaves_the_tokens_as_they_were() {
    let dir = tempfile::tempdir().unwrap();
    // an OAuth1 file, but no OAuth2 file
    std::fs::write(
        dir.path().join("oauth1_token.json"),
        r#"{"oauth_token":"NEW","oauth_token_secret":"NEW"}"#,
    )
    .unwrap();
    let old1 = OAuth1Token::from_map(map(serde_json::json!({"oauth_token": "OLD"})));
    let old2 = OAuth2Token::from_map(map(serde_json::json!({"access_token": "OLD"})));
    let mut t = Tokens::new(Some(old1.clone()), Some(old2.clone()));
    assert!(t.load_from_dir(dir.path()).is_err());
    assert_eq!(t.oauth1, Some(old1));
    assert_eq!(t.oauth2, Some(old2));
}

#[cfg(unix)]
#[test]
fn the_files_are_private_complete_and_leave_nothing_behind() {
    use std::os::unix::fs::PermissionsExt;
    let mut t = Tokens::default();
    t.load_from_dir(&golden_path("export_token_files")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("t");
    t.export_to_dir(&out).unwrap();
    t.export_to_dir(&out).unwrap(); // over the old files
    let mut names: Vec<String> = std::fs::read_dir(&out)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["oauth1_token.json", "oauth2_token.json"]);
    for n in &names {
        let mode = std::fs::metadata(out.join(n)).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{n}");
    }
}

#[cfg(unix)]
#[test]
fn a_token_directory_behind_a_symlink_works() {
    let mut t = Tokens::default();
    t.load_from_dir(&golden_path("export_token_files")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("real");
    let link = dir.path().join("link");
    std::fs::create_dir(&real).unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();
    t.export_to_dir(&link).unwrap();
    let mut back = Tokens::default();
    back.load_from_dir(&link).unwrap();
    assert_eq!(back, t);
}

#[test]
fn no_debug_output_shows_a_key_a_secret_or_a_ticket() {
    use garmin_connect::oauth1::KeySecret;
    use garmin_connect::sso::SignIn;
    let k = KeySecret::new("CONSUMER-KEY-VALUE", "CONSUMER-SECRET-VALUE");
    assert!(!format!("{k:?}").contains("VALUE"));
    let t = SignIn::Ticket("ST-TICKET-VALUE".to_owned());
    assert!(!format!("{t:?}").contains("VALUE"));
    let c = garmin_connect::Credentials::new("user@example.com", "PASSWORD-VALUE");
    assert!(!format!("{c:?}").contains("VALUE"));
}
