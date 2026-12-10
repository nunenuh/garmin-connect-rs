//! Shared test helpers. Every test talks to this fake server, never to real Garmin.

use wiremock::MockServer;

/// Start a fake Garmin server on a random local port. Use `server.uri()` as the base URL.
pub async fn fake_garmin() -> MockServer {
    MockServer::start().await
}
