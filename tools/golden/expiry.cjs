// Runs garmin-connect 1.6.2's setOauth2TokenExpiresAt (HttpClient.js:481) at a frozen
// time in the TZ this process was started with. Called by capture.mjs once per TZ.
const { HttpClient } = require("garmin-connect/dist/common/HttpClient.js");
const nowMs = Number(process.argv[2]);
Date.now = () => nowMs;
const set = (t) => HttpClient.prototype.setOauth2TokenExpiresAt.call({}, t);
const inputs = [
  { access_token: "AT1", expires_in: 3600, refresh_token_expires_in: 7200 },
  { access_token: "AT1" },
  { access_token: "AT1", expires_in: null, refresh_token_expires_in: true },
  { access_token: "AT1", expires_in: 3600, refresh_token_expires_in: "7200" },
  { access_token: "AT1", expires_in: "3600", refresh_token_expires_in: 7200 },
];
const out = inputs.map((input) => {
  try {
    return { input, output: JSON.parse(JSON.stringify(set({ ...input }))) };
  } catch (e) {
    return { input, error: `${e.name}: ${e.message}` };
  }
});
process.stdout.write(JSON.stringify({ tz: process.env.TZ, now_ms: nowMs, cases: out }));
