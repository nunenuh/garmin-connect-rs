//! Garmin endpoint URLs. Ports `dist/garmin/UrlClass.js` (garmin-connect 1.6.2)
//! and the consumer URL hard-coded at `dist/common/HttpClient.js:67`.

const DEFAULT_DOMAIN: &str = "garmin.com";
const OAUTH_CONSUMER_URL: &str = "https://thegarth.s3.amazonaws.com/oauth_consumer.json";

/// The URLs the client talks to. `Urls::new("garmin.cn")` for China;
/// [`Urls::with_bases`] to point everything at a test server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Urls {
    sso_origin: String,
    api: String,
    modern: String,
    oauth_consumer: String,
}

impl Default for Urls {
    fn default() -> Self {
        Self::new(DEFAULT_DOMAIN)
    }
}

impl Urls {
    /// URLs for a Garmin domain, as `new UrlClass(domain)` builds them.
    #[must_use]
    pub fn new(domain: &str) -> Self {
        Self::with_bases(
            &format!("https://sso.{domain}"),
            &format!("https://connectapi.{domain}"),
            &format!("https://connect.{domain}/modern"),
        )
    }

    /// URLs with explicit bases: the SSO origin, the Connect API and Connect "modern".
    #[must_use]
    pub fn with_bases(sso_origin: &str, connect_api: &str, connect_modern: &str) -> Self {
        Self {
            sso_origin: sso_origin.to_owned(),
            api: connect_api.to_owned(),
            modern: connect_modern.to_owned(),
            oauth_consumer: OAUTH_CONSUMER_URL.to_owned(),
        }
    }

    /// Replace the URL of the OAuth consumer key file.
    #[must_use]
    pub fn with_oauth_consumer_url(mut self, url: &str) -> Self {
        url.clone_into(&mut self.oauth_consumer);
        self
    }

    /// `GC_MODERN`.
    #[must_use]
    pub fn gc_modern(&self) -> String {
        self.modern.clone()
    }

    /// `GARMIN_SSO_ORIGIN`.
    #[must_use]
    pub fn garmin_sso_origin(&self) -> String {
        self.sso_origin.clone()
    }

    /// `GC_API`.
    #[must_use]
    pub fn gc_api(&self) -> String {
        self.api.clone()
    }

    /// `GARMIN_SSO`.
    #[must_use]
    pub fn garmin_sso(&self) -> String {
        format!("{}/sso", self.sso_origin)
    }

    /// `GARMIN_SSO_EMBED`.
    #[must_use]
    pub fn garmin_sso_embed(&self) -> String {
        format!("{}/sso/embed", self.sso_origin)
    }

    /// `SIGNIN_URL`.
    #[must_use]
    pub fn signin_url(&self) -> String {
        format!("{}/signin", self.garmin_sso())
    }

    /// `OAUTH_URL`.
    #[must_use]
    pub fn oauth_url(&self) -> String {
        format!("{}/oauth-service/oauth", self.api)
    }

    /// `USER_PROFILE`.
    #[must_use]
    pub fn user_profile(&self) -> String {
        format!("{}/userprofile-service/socialProfile", self.api)
    }

    /// `USER_SETTINGS` (the original keeps the trailing slash).
    #[must_use]
    pub fn user_settings(&self) -> String {
        format!(
            "{}/userprofile-service/userprofile/user-settings/",
            self.api
        )
    }

    /// `ACTIVITIES`.
    #[must_use]
    pub fn activities(&self) -> String {
        format!(
            "{}/activitylist-service/activities/search/activities",
            self.api
        )
    }

    /// `DAILY_STEPS` (append `<date>/<date>`).
    #[must_use]
    pub fn daily_steps(&self) -> String {
        format!("{}/usersummary-service/stats/steps/daily/", self.api)
    }

    /// `DAILY_SLEEP`.
    #[must_use]
    pub fn daily_sleep(&self) -> String {
        format!("{}/sleep-service/sleep/dailySleepData", self.api)
    }

    /// `DAILY_WEIGHT`: the day view, to which `/<date>` is appended.
    #[must_use]
    pub fn daily_weight(&self) -> String {
        format!("{}/weight-service/weight/dayview", self.api)
    }

    /// `UPDATE_WEIGHT`.
    #[must_use]
    pub fn update_weight(&self) -> String {
        format!("{}/weight-service/user-weight", self.api)
    }

    /// `DAILY_HYDRATION`: the day's data, to which `/<date>` is appended.
    #[must_use]
    pub fn daily_hydration(&self) -> String {
        format!(
            "{}/usersummary-service/usersummary/hydration/allData",
            self.api
        )
    }

    /// `HYDRATION_LOG`.
    #[must_use]
    pub fn hydration_log(&self) -> String {
        format!("{}/usersummary-service/usersummary/hydration/log", self.api)
    }

    /// `GOLF_SCORECARD_SUMMARY`.
    #[must_use]
    pub fn golf_scorecard_summary(&self) -> String {
        format!("{}/gcs-golfcommunity/api/v2/scorecard/summary", self.api)
    }

    /// `GOLF_SCORECARD_DETAIL`: the query `scorecard-ids` is added by the caller.
    #[must_use]
    pub fn golf_scorecard_detail(&self) -> String {
        format!("{}/gcs-golfcommunity/api/v2/scorecard/detail", self.api)
    }

    /// An API path (starting with `/`) on the API host.
    #[must_use]
    pub fn api_path(&self, path: &str) -> String {
        format!("{}{path}", self.api)
    }

    /// `DAILY_HEART_RATE`.
    #[must_use]
    pub fn daily_heart_rate(&self) -> String {
        format!("{}/wellness-service/wellness/dailyHeartRate", self.api)
    }

    /// `WORKOUTS`: the workout list.
    #[must_use]
    pub fn workouts(&self) -> String {
        format!("{}/workout-service/workouts", self.api)
    }

    /// `WORKOUT(id)`: one workout; without an id, the collection URL (used to add).
    #[must_use]
    pub fn workout(&self, id: Option<&str>) -> String {
        match id {
            Some(id) if !id.is_empty() => format!("{}/workout-service/workout/{id}", self.api),
            _ => format!("{}/workout-service/workout", self.api),
        }
    }

    /// `ACTIVITY` (append the id).
    #[must_use]
    pub fn activity(&self) -> String {
        format!("{}/activity-service/activity/", self.api)
    }

    /// `STAT_ACTIVITIES`.
    #[must_use]
    pub fn stat_activities(&self) -> String {
        format!("{}/fitnessstats-service/activity", self.api)
    }

    /// `DOWNLOAD_ZIP` (append the id).
    #[must_use]
    pub fn download_zip(&self) -> String {
        format!("{}/download-service/files/activity/", self.api)
    }

    /// `DOWNLOAD_GPX` (append the id).
    #[must_use]
    pub fn download_gpx(&self) -> String {
        format!("{}/download-service/export/gpx/activity/", self.api)
    }

    /// `DOWNLOAD_TCX` (append the id).
    #[must_use]
    pub fn download_tcx(&self) -> String {
        format!("{}/download-service/export/tcx/activity/", self.api)
    }

    /// `DOWNLOAD_KML` (append the id).
    #[must_use]
    pub fn download_kml(&self) -> String {
        format!("{}/download-service/export/kml/activity/", self.api)
    }

    /// `UPLOAD` (the caller appends `.<format>`).
    #[must_use]
    pub fn upload(&self) -> String {
        format!("{}/upload-service/upload/", self.api)
    }

    /// `OAUTH_CONSUMER_URL`.
    #[must_use]
    pub fn oauth_consumer_url(&self) -> String {
        self.oauth_consumer.clone()
    }
}
