//! The `garmin.cn` domain: every URL the client builds moves with the domain, and nothing else
//! in the crate names a Garmin host. (No test calls the real Garmin, so this checks how the
//! requests are built, not that China's servers answer; no `garmin.cn` account has run it.)

use garmin_connect::{Credentials, GarminConnect, Urls};

/// Every URL a `Urls` can give, with sample arguments.
fn all(u: &Urls) -> Vec<(&'static str, String)> {
    vec![
        ("gc_modern", u.gc_modern()),
        ("garmin_sso_origin", u.garmin_sso_origin()),
        ("gc_api", u.gc_api()),
        ("garmin_sso", u.garmin_sso()),
        ("garmin_sso_embed", u.garmin_sso_embed()),
        ("signin_url", u.signin_url()),
        ("oauth_url", u.oauth_url()),
        ("user_profile", u.user_profile()),
        ("user_settings", u.user_settings()),
        ("activities", u.activities()),
        ("daily_steps", u.daily_steps()),
        ("daily_sleep", u.daily_sleep()),
        ("daily_weight", u.daily_weight()),
        ("update_weight", u.update_weight()),
        ("daily_hydration", u.daily_hydration()),
        ("hydration_log", u.hydration_log()),
        ("golf_scorecard_summary", u.golf_scorecard_summary()),
        ("golf_scorecard_detail", u.golf_scorecard_detail()),
        ("daily_heart_rate", u.daily_heart_rate()),
        ("workouts", u.workouts()),
        ("activity", u.activity()),
        ("stat_activities", u.stat_activities()),
        ("download_zip", u.download_zip()),
        ("download_gpx", u.download_gpx()),
        ("download_tcx", u.download_tcx()),
        ("download_kml", u.download_kml()),
        ("upload", u.upload()),
        ("api_path", u.api_path("/x/y")),
        ("workout", u.workout(Some("7"))),
        ("workout_none", u.workout(None)),
    ]
}

#[test]
fn every_url_is_the_com_url_with_the_host_swapped() {
    let (com, cn) = (Urls::new("garmin.com"), Urls::new("garmin.cn"));
    let (com, cn) = (all(&com), all(&cn));
    assert_eq!(com.len(), cn.len());
    for ((name, c), (_, n)) in com.iter().zip(&cn) {
        assert!(c.contains("garmin.com"), "{name}: {c}");
        assert!(!n.contains("garmin.com"), "{name}: {n}");
        assert_eq!(&c.replace("garmin.com", "garmin.cn"), n, "{name}");
    }
}

#[test]
fn the_list_covers_every_public_getter() {
    // a getter added to urls.rs without a line above would escape the test; count them
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/urls.rs")).unwrap();
    let getters = src
        .lines()
        .filter(|l| l.starts_with("    pub fn ") && l.contains("&self"))
        // the consumer file is on S3, not on a Garmin host (in the original too)
        .filter(|l| !l.contains("oauth_consumer_url"))
        .count();
    // `all` has one extra entry: `workout` is called with and without an id
    assert_eq!(getters, all(&Urls::default()).len() - 1);
}

#[test]
fn no_other_source_file_names_a_garmin_host() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
    let mut seen = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") || path.ends_with("urls.rs") {
            continue;
        }
        seen += 1;
        let text = std::fs::read_to_string(&path).unwrap();
        for (i, line) in text.lines().enumerate() {
            let code = line.trim_start();
            if code.starts_with("//") {
                continue;
            }
            for host in ["garmin.com", "garmin.cn"] {
                assert!(
                    !code.contains(host),
                    "{}:{}: names {host}: {line}",
                    path.display(),
                    i + 1
                );
            }
        }
    }
    assert!(seen > 10, "the scan found {seen} files");
}

#[test]
fn a_client_for_garmin_cn_holds_only_cn_urls() {
    let gc = GarminConnect::new(Credentials::new("u", "p"), "garmin.cn").unwrap();
    let shown = format!("{gc:?}");
    assert!(shown.contains("sso.garmin.cn"), "{shown}");
    assert!(!shown.contains("garmin.com"), "{shown}");
    let gc = GarminConnect::builder(Credentials::new("u", "p"))
        .domain("garmin.cn")
        .build()
        .unwrap();
    let shown = format!("{gc:?}");
    assert!(shown.contains("connectapi.garmin.cn"), "{shown}");
    assert!(!shown.contains("garmin.com"), "{shown}");
}
