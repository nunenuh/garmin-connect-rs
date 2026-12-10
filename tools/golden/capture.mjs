// Records the exact requests garmin-connect 1.6.2 sends, on the wire, against a
// local fake server. Nothing leaves the machine: an axios adapter rewrites every
// URL to http://127.0.0.1:<port>/<original-host>/<path> and then hands the request
// to axios's real Node http adapter, so headers and body bytes are what the library
// would really send. Clock and Math.random are frozen, so runs are byte-identical.
//
// Usage: node capture.mjs            (writes ../../tests/golden/*.json)
process.env.TZ = "UTC";
import http from "node:http";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const HERE = path.dirname(fileURLToPath(import.meta.url));
const OUT = path.resolve(HERE, "../../tests/golden");
const NOW_MS = 1765324800000; // 2025-12-10T00:00:00Z
const VERSIONS = Object.fromEntries(
  ["garmin-connect", "axios", "form-data", "oauth-1.0a", "qs", "luxon"].map((n) => [
    n,
    require(`${n}/package.json`).version,
  ]),
);

// ---- frozen clock and randomness -------------------------------------------
let seed = 0;
function reseed() {
  seed = 0x9e3779b9;
}
Math.random = () => {
  seed = (seed + 0x6d2b79f5) | 0;
  let t = seed;
  t = Math.imul(t ^ (t >>> 15), t | 1);
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
Date.now = () => NOW_MS;
// oauth-1.0a reads the clock with `new Date()`, not Date.now().
const RealDate = Date;
globalThis.Date = class extends RealDate {
  constructor(...args) {
    super(...(args.length ? args : [NOW_MS]));
  }
  static now() {
    return NOW_MS;
  }
};
// form-data makes its multipart boundary with crypto.randomBytes(12).
const nodeCrypto = require("node:crypto");
nodeCrypto.randomBytes = (n) => Buffer.from(Array.from({ length: n }, () => Math.floor(Math.random() * 256)));

// ---- fake server ------------------------------------------------------------
let mode = "ok";
let log = [];
let exchangeCalls = 0;
let lastTokens;

// Every byte value that breaks text decoding: NUL, invalid UTF-8, a zip header.
const BINARY = Buffer.from([0x50, 0x4b, 0x03, 0x04, 0x00, 0xff, 0xfe, 0x80, 0xc3, 0x28, 0x0a, 0x0d, 0x7b, 0x22]);
const consumer = { consumer_key: "CK", consumer_secret: "CS" };
const tokensJson = (access) => ({
  scope: "x",
  jti: "j",
  access_token: access,
  token_type: "Bearer",
  refresh_token: "RT1",
  expires_in: 3600,
  refresh_token_expires_in: 7200,
});
const page = (title, extra) => `<html><head><title>${title}</title></head><body>${extra}</body></html>`;

function respond(host, p, method, headers, res) {
  const send = (status, body, type, extraHeaders = {}) => {
    res.writeHead(status, { "content-type": type, ...extraHeaders });
    res.end(typeof body === "string" ? body : JSON.stringify(body));
  };
  if (host === "thegarth.s3.amazonaws.com" && p === "/oauth_consumer.json" && mode === "login_consumer_404")
    return send(404, "<Error>NoSuchKey</Error>", "application/xml");
  if (host === "connectapi.garmin.com" && p === "/oauth-service/oauth/preauthorized" && mode === "login_preauth_500")
    return send(500, { error: "preauth down" }, "application/json");
  if (host === "connectapi.garmin.com" && p === "/oauth-service/oauth/exchange/user/2.0" && mode === "login_exchange_500")
    return send(500, { error: "exchange down" }, "application/json");
  if (host === "thegarth.s3.amazonaws.com" && p === "/oauth_consumer.json")
    return send(200, consumer, "application/json");
  if (host === "sso.garmin.com" && p === "/sso/embed" && mode === "login_embed_500")
    return send(500, "<h1>down</h1>", "text/html");
  if (host === "sso.garmin.com" && p === "/sso/embed")
    return send(200, page("embed", ""), "text/html", { "set-cookie": "GARMIN-SSO=cookie1; Path=/" });
  if (host === "sso.garmin.com" && p === "/sso/signin" && method === "GET") {
    const csrf = mode === "login_no_csrf" ? "" : '<input type="hidden" name="_csrf" value="CSRF123" />';
    return send(200, page("GARMIN Authentication Application", csrf), "text/html");
  }
  if (host === "sso.garmin.com" && p === "/sso/signin" && method === "POST") {
    const ticket = 'var response_url = "https://sso.garmin.com/sso/embed?ticket=ST-TICKET-1";';
    const bodies = {
      login_account_locked: page("GARMIN Authentication Application", 'var status="LOCKED";'),
      login_account_locked_spaces: page("Success", `var status = "LOCKED"; ${ticket}`),
      login_update_phone: page("Update Phone Number", ""),
      login_no_ticket: page("GARMIN Authentication Application", "Invalid sign in"),
    };
    return send(200, bodies[mode] ?? page("Success", ticket), "text/html");
  }
  if (host === "connectapi.garmin.com" && p === "/oauth-service/oauth/preauthorized")
    return send(200, "oauth_token=OT1&oauth_token_secret=OS1", "text/plain");
  if (host === "connectapi.garmin.com" && p === "/oauth-service/oauth/exchange/user/2.0") {
    exchangeCalls++;
    if (mode === "get_401_refresh_fails") return send(500, { error: "exchange down" }, "application/json");
    return send(200, tokensJson(mode.startsWith("get_401") ? "AT2" : "AT1"), "application/json");
  }
  if (host === "connectapi.garmin.com" && p === "/test/resource" && mode === "get_401_after_refresh")
    return send(401, { error: "still expired" }, "application/json");
  if (host === "connectapi.garmin.com" && p === "/test/resource") {
    if (headers.authorization === "Bearer AT_EXPIRED") return send(401, { error: "expired" }, "application/json");
    return send(200, { ok: true, method }, "application/json");
  }
  if (host === "connectapi.garmin.com" && p === "/test/fail") return send(500, { error: "boom" }, "application/json");
  // Binary, XML and upload fixtures for the request-options captures (full-port step 01).
  if (host === "connectapi.garmin.com" && (p === "/test/binary" || p.startsWith("/upload-service/upload/")) && headers.authorization === "Bearer AT_EXPIRED")
    return send(401, { error: "expired" }, "application/json");
  if (host === "connectapi.garmin.com" && p === "/test/binary" && mode === "get_bytes_500") return send(500, { error: "boom" }, "application/json");
  if (host === "connectapi.garmin.com" && p === "/test/binary") {
    res.writeHead(200, { "content-type": "application/zip" });
    return res.end(BINARY);
  }
  if (host === "connectapi.garmin.com" && p === "/test/xml")
    return send(200, '<?xml version="1.0" encoding="UTF-8"?><gpx><name>Café run</name></gpx>', "application/gpx+xml");
  if (host === "connectapi.garmin.com" && p === "/test/bom") {
    res.writeHead(200, { "content-type": "application/gpx+xml" });
    return res.end(Buffer.concat([Buffer.from([0xef, 0xbb, 0xbf]), Buffer.from("<gpx><name>Café</name></gpx>")]));
  }
  if (host === "connectapi.garmin.com" && p.startsWith("/upload-service/upload/"))
    return send(200, { detailedImportResult: { uploadId: 1, successes: [], failures: [] } }, "application/json");
  // Fixture for adding a workout (full-port step 07).
  if (host === "connectapi.garmin.com" && p === "/workout-service/workout" && method === "POST")
    return send(200, { workoutId: 9003, workoutName: "created" }, "application/json");
  // Fixtures for steps and heart rate (full-port step 09).
  if (host === "connectapi.garmin.com" && p.startsWith("/usersummary-service/stats/steps/daily/")) {
    if (mode === "get_steps_500") return send(500, { error: "boom" }, "application/json");
    if (mode === "get_steps_not_array") return send(200, { not: "a list" }, "application/json");
    return send(200, [{ calendarDate: "2025-12-10", totalSteps: 8123 }, { calendarDate: "2025-12-09", totalSteps: 1 }], "application/json");
  }
  if (host === "connectapi.garmin.com" && p === "/wellness-service/wellness/dailyHeartRate") {
    if (mode === "get_heart_rate_500") return send(500, { error: "boom" }, "application/json");
    return send(200, { calendarDate: "2025-12-10", restingHeartRate: 48, maxHeartRate: 171 }, "application/json");
  }
  // Fixtures for sleep (full-port step 10).
  if (host === "connectapi.garmin.com" && p === "/sleep-service/sleep/dailySleepData") {
    if (mode.endsWith("_500")) return send(500, { error: "boom" }, "application/json");
    if (mode.endsWith("_empty")) return send(200, "", "application/json");
    if (mode.endsWith("_no_dto")) return send(200, { other: 1 }, "application/json");
    if (mode.endsWith("_missing_end")) return send(200, { dailySleepDTO: { sleepStartTimestampGMT: 1765299000000 } }, "application/json");
    if (mode.endsWith("_null_start")) return send(200, { dailySleepDTO: { sleepStartTimestampGMT: null, sleepEndTimestampGMT: 5400000 } }, "application/json");
    if (mode.endsWith("_blank_start")) return send(200, { dailySleepDTO: { sleepStartTimestampGMT: " ", sleepEndTimestampGMT: 5400000 } }, "application/json");
    if (mode.endsWith("_text_start")) return send(200, { dailySleepDTO: { sleepStartTimestampGMT: "abc", sleepEndTimestampGMT: 5400000 } }, "application/json");
    return send(200, { dailySleepDTO: { calendarDate: "2025-12-10", sleepStartTimestampGMT: 1765299000000, sleepEndTimestampGMT: 1765326300000, sleepTimeSeconds: 27300 } }, "application/json");
  }
  // Fixtures for weight (full-port step 11).
  if (host === "connectapi.garmin.com" && p.startsWith("/weight-service/weight/dayview/")) {
    if (mode.endsWith("_500")) return send(500, { error: "boom" }, "application/json");
    if (mode.endsWith("_empty")) return send(200, "", "application/json");
    if (mode.endsWith("_no_total_average")) return send(200, { dateWeightList: [] }, "application/json");
    if (mode.endsWith("_string")) return send(200, { totalAverage: { weight: "80000" } }, "application/json");
    if (mode.endsWith("_zero")) return send(200, { totalAverage: { weight: 0 } }, "application/json");
    return send(200, { startDate: "2025-12-10", totalAverage: { weight: 80000.5 }, dateWeightList: [{ weight: 80000.5 }] }, "application/json");
  }
  if (host === "connectapi.garmin.com" && p === "/weight-service/user-weight" && method === "POST") {
    if (mode.endsWith("_500")) return send(500, { error: "boom" }, "application/json");
    return send(200, { status: "ok" }, "application/json");
  }
  // Fixtures for hydration (full-port step 12).
  if (host === "connectapi.garmin.com" && p.startsWith("/usersummary-service/usersummary/hydration/allData/")) {
    if (mode.endsWith("_500")) return send(500, { error: "boom" }, "application/json");
    if (mode.endsWith("_empty")) return send(200, "", "application/json");
    if (mode.endsWith("_zero")) return send(200, { valueInML: 0, goalInML: 2800 }, "application/json");
    if (mode.endsWith("_no_value")) return send(200, { goalInML: 2800 }, "application/json");
    if (mode.endsWith("_string")) return send(200, { valueInML: "250" }, "application/json");
    if (mode.endsWith("_true")) return send(200, { valueInML: true }, "application/json");
    if (mode.endsWith("_exp")) return send(200, { valueInML: "1e3" }, "application/json");
    if (mode.endsWith("_text")) return send(200, { valueInML: "abc" }, "application/json");
    return send(200, { calendarDate: "2025-12-10", valueInML: 2500, goalInML: 2800 }, "application/json");
  }
  if (host === "connectapi.garmin.com" && p === "/usersummary-service/usersummary/hydration/log" && method === "PUT") {
    if (mode.endsWith("_put_500")) return send(500, { error: "boom" }, "application/json");
    return send(200, { status: "logged" }, "application/json");
  }
  // Fixtures for golf (full-port step 13).
  if (host === "connectapi.garmin.com" && p.startsWith("/gcs-golfcommunity/api/v2/scorecard/")) {
    if (mode.endsWith("_500")) return send(500, { error: "boom" }, "application/json");
    if (mode.endsWith("_empty")) return send(200, "", "application/json");
    if (p.endsWith("/summary")) return send(200, { scorecardSummaries: [{ id: 123456789012, courseName: "Test GC", strokes: 82 }] }, "application/json");
    return send(200, { scorecardDetails: [{ scorecard: { id: 123456789012, holes: [{ number: 1, strokes: 5 }] } }] }, "application/json");
  }
  // Fixtures for the workout reads and delete (full-port step 06).
  if (host === "connectapi.garmin.com" && p === "/workout-service/workouts")
    return send(200, [{ workoutId: 9001, workoutName: "Easy 5k" }, { workoutId: 9002, workoutName: "Hill repeats" }], "application/json");
  if (host === "connectapi.garmin.com" && p.startsWith("/workout-service/workout/") && method === "POST")
    return send(200, { deleted: true }, "application/json");
  if (host === "connectapi.garmin.com" && p.startsWith("/workout-service/workout/"))
    return send(200, { workoutId: 9001, workoutName: "Easy 5k", sportType: { sportTypeKey: "running" } }, "application/json");
  // Fixtures for the activity reads and user settings (full-port step 02).
  if (host === "connectapi.garmin.com" && p === "/userprofile-service/userprofile/user-settings/")
    return send(200, { displayName: "test-display", activityClass: 4095, measurementSystem: "metric" }, "application/json");
  if (host === "connectapi.garmin.com" && p === "/activitylist-service/activities/search/activities")
    return send(200, [{ activityId: 123, activityName: "Morning Run" }, { activityId: 124, activityName: "Evening Turbo" }], "application/json");
  if (host === "connectapi.garmin.com" && p.startsWith("/activity-service/activity/") && method === "POST")
    return send(200, { deleted: true }, "application/json");
  if (host === "connectapi.garmin.com" && p.startsWith("/activity-service/activity/"))
    return send(200, { activityId: 123, activityName: "Morning Run", distance: 10234.5 }, "application/json");
  // Download fixtures for the download/delete captures (full-port step 03). The tcx
  // answer starts with a UTF-8 BOM: the text path drops it before writing.
  if (host === "connectapi.garmin.com" && p.startsWith("/download-service/export/tcx/activity/")) {
    res.writeHead(200, { "content-type": "application/tcx+xml" });
    return res.end(Buffer.concat([Buffer.from([0xef, 0xbb, 0xbf]), Buffer.from('<?xml version="1.0" encoding="UTF-8"?><tcx><Activity>Café run</Activity></tcx>')]));
  }
  if (host === "connectapi.garmin.com" && p.startsWith("/download-service/export/gpx/activity/"))
    return send(200, '<?xml version="1.0" encoding="UTF-8"?><gpx><trk><name>Café run</name></trk></gpx>', "application/gpx+xml");
  if (host === "connectapi.garmin.com" && p.startsWith("/download-service/export/kml/activity/"))
    return send(200, '<?xml version="1.0" encoding="UTF-8"?><kml><Document><name>Café run</name></Document></kml>', "application/vnd.google-earth.kml+xml");
  if (host === "connectapi.garmin.com" && p.startsWith("/download-service/files/activity/")) {
    res.writeHead(200, { "content-type": "application/zip" });
    return res.end(BINARY);
  }
  if (host === "connectapi.garmin.com" && p === "/fitnessstats-service/activity")
    return send(200, { activityTypeMetrics: [{ typeId: 1, typeName: "running", duration: { total: 367200 } }] }, "application/json");
  if (host === "connectapi.garmin.com" && p === "/userprofile-service/socialProfile") {
    if (mode.endsWith("_profile_500")) return send(500, { error: "boom" }, "application/json");
    if (mode.endsWith("_no_profile_id")) return send(200, { displayName: "test-display" }, "application/json");
    if (mode.endsWith("_null_profile_id")) return send(200, { displayName: "test-display", profileId: null }, "application/json");
    return send(200, { displayName: "test-display", profileId: 42 }, "application/json");
  }
  return send(404, { error: "no fixture", host, p }, "application/json");
}

const server = http.createServer((req, res) => {
  const chunks = [];
  req.on("data", (c) => chunks.push(c));
  req.on("end", () => {
    const u = new URL(req.url, "http://x");
    const [, host, ...rest] = u.pathname.split("/");
    const p = "/" + rest.join("/");
    const body = Buffer.concat(chunks);
    const headers = [];
    for (let i = 0; i < req.rawHeaders.length; i += 2) {
      const k = req.rawHeaders[i];
      // Host and Content-Length are set by the transport (rewritten URL / body size).
      headers.push([k, k.toLowerCase() === "host" ? host : req.rawHeaders[i + 1]]);
    }
    log.push({
      method: req.method,
      url: `https://${host}${p}${u.search}`,
      host,
      path: p,
      query: [...u.searchParams.entries()],
      headers,
      body_utf8: body.toString("utf8"),
      body_base64: body.toString("base64"),
    });
    respond(host, p, req.method, req.headers, res);
  });
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const PORT = server.address().port;

// ---- route axios (shared instance) to the fake server -------------------------
const axios = require("axios");
const httpAdapter = axios.getAdapter("http");
axios.defaults.adapter = (config) => {
  // Copy, never mutate: the library retries with the same config object after a 401.
  const full = new URL(axios.getUri(config));
  // A retry after a 401 reuses the config the adapter already rewrote; keep it.
  const local = full.host === `127.0.0.1:${PORT}`;
  return httpAdapter({
    ...config,
    url: local ? `http://${full.host}${full.pathname}${full.search}` : `http://127.0.0.1:${PORT}/${full.host}${full.pathname}${full.search}`,
    params: undefined,
    baseURL: undefined,
  });
};

const { GarminConnect } = require("garmin-connect");
const { HttpClient } = require("garmin-connect/dist/common/HttpClient.js");

const API = "https://connectapi.garmin.com";
const OAUTH1 = { oauth_token: "OT1", oauth_token_secret: "OS1" };
const oauth2 = (access) => ({
  ...tokensJson(access),
  expires_at: NOW_MS / 1000 + 3600,
  refresh_token_expires_at: NOW_MS / 1000 + 7200,
});

const withTimeout = (p, ms) =>
  Promise.race([p, new Promise((_, rej) => setTimeout(() => rej(new Error(`no answer after ${ms}ms`)), ms))]);

async function scenario(name, fn) {
  reseed();
  mode = name;
  log = [];
  exchangeCalls = 0;
  const quiet = console.log;
  const quietErr = console.error;
  console.log = () => {};
  console.error = () => {};
  let outcome;
  try {
    outcome = { result: await fn() };
  } catch (e) {
    outcome = { error: e.message };
  } finally {
    console.log = quiet;
    console.error = quietErr;
  }
  const file = { scenario: name, versions: VERSIONS, frozen_now_ms: NOW_MS, tz: "UTC", ...outcome, ...(lastTokens ? { tokens_after: lastTokens } : {}), requests: log };
  lastTokens = undefined;
  fs.writeFileSync(path.join(OUT, `${name}.json`), JSON.stringify(file, null, 2) + "\n");
  console.log(`${name}: ${log.length} request(s)${outcome.error ? `, error: ${outcome.error}` : ""}`);
}

const newGc = () => new GarminConnect({ username: "test-user@example.com", password: "test-pass word&+" });
const loggedIn = (access = "AT1") => {
  const gc = newGc();
  gc.loadToken({ ...OAUTH1 }, oauth2(access));
  return gc;
};

fs.mkdirSync(OUT, { recursive: true });

for (const name of ["login_ok", "login_no_csrf", "login_no_ticket", "login_account_locked", "login_account_locked_spaces", "login_update_phone", "login_embed_500"]) {
  await scenario(name, async () => {
    const gc = newGc();
    await gc.login();
    return gc.exportToken();
  });
}
// Failures inside the token steps; record which tokens the client holds afterwards.
for (const name of ["login_consumer_404", "login_preauth_500", "login_exchange_500"]) {
  let gc;
  await scenario(name, async () => {
    gc = newGc();
    try {
      await gc.login();
    } finally {
      lastTokens = { oauth1: gc.client.oauth1Token ?? "undefined", oauth2: gc.client.oauth2Token ?? "undefined" };
    }
  });
}
await scenario("get_ok", () => loggedIn().get(`${API}/test/resource?b=2&a=1`));
await scenario("post_ok", () => loggedIn().post(`${API}/test/resource`, { rpe: 7, note: "hi" }));
await scenario("put_ok", () => loggedIn().put(`${API}/test/resource`, { name: "Run" }));
await scenario("delete_ok", () => loggedIn().client.delete(`${API}/test/resource`));
await scenario("get_500", () => loggedIn().get(`${API}/test/fail`));
await scenario("get_profile", () => loggedIn().getUserProfile());
await scenario("get_401_then_refresh", async () => {
  const gc = loggedIn("AT_EXPIRED");
  const r = await gc.get(`${API}/test/resource`);
  return { response: r, tokens_after: gc.exportToken(), exchange_calls: exchangeCalls };
});
await scenario("get_401_after_refresh", async () => {
  const gc = loggedIn("AT_EXPIRED");
  try {
    return await gc.get(`${API}/test/resource`);
  } finally {
    lastTokens = { oauth1: gc.client.oauth1Token ?? "undefined", oauth2: gc.client.oauth2Token ?? "undefined" };
  }
});
// ---- request options (full-port step 01) ---------------------------------------
const bytesOut = (r) => ({ is_buffer: Buffer.isBuffer(r), base64: Buffer.from(r).toString("base64") });
const PARAMS = {
  start: 0,
  limit: 20,
  activityType: undefined,
  subActivityType: null,
  q: "a b&c+d/é~*'()!:@$,;=?[]#%",
  flag: true,
  ratio: 1.5,
  empty: "",
};
await scenario("get_params", () => loggedIn().get(`${API}/test/resource`, { params: PARAMS }));
await scenario("get_params_with_query", () => loggedIn().get(`${API}/test/resource?x=1&a=b c`, { params: { y: 2 } }));
await scenario("get_params_401_then_refresh", async () => {
  const gc = loggedIn("AT_EXPIRED");
  const r = await gc.get(`${API}/test/resource`, { params: { start: 0, limit: 20 } });
  return { response: r, exchange_calls: exchangeCalls };
});
await scenario("get_bytes", async () => bytesOut(await loggedIn().get(`${API}/test/binary`, { responseType: "arraybuffer" })));
await scenario("get_bytes_401_then_refresh", async () => {
  const gc = loggedIn("AT_EXPIRED");
  const r = await gc.get(`${API}/test/binary`, { responseType: "arraybuffer" });
  return { ...bytesOut(r), exchange_calls: exchangeCalls };
});
await scenario("get_bytes_500", () => loggedIn().get(`${API}/test/binary`, { responseType: "arraybuffer" }));
await scenario("get_text_xml", () => loggedIn().get(`${API}/test/xml`));
const UPLOAD = path.join(OUT, "fixtures", "upload_tiny.fit");
await scenario("upload_fit", () => loggedIn().uploadActivity(UPLOAD, "fit"));
await scenario("get_text_bom", async () => {
  const r = await loggedIn().get(`${API}/test/bom`);
  return { text: r, utf8_base64: Buffer.from(r, "utf8").toString("base64") };
});
// form-data escapes CR, LF and '"' in the file name; non-ASCII is sent as raw UTF-8.
await scenario("upload_odd_name", () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "gc-golden-"));
  const odd = path.join(dir, 'run "café"\r\nx.fit');
  fs.copyFileSync(UPLOAD, odd);
  return loggedIn().uploadActivity(odd, "fit");
});
// A 401 on an upload: the retry re-sends a file stream that is already consumed.
await scenario("upload_401_then_refresh", async () => {
  const gc = loggedIn("AT_EXPIRED");
  const r = await withTimeout(gc.uploadActivity(UPLOAD, "fit"), 1500);
  return { response: r, exchange_calls: exchangeCalls };
});

// ---- activity reads and user settings (full-port step 02) ----------------------
await scenario("get_user_settings", () => loggedIn().getUserSettings());
await scenario("get_activities", () => loggedIn().getActivities(0, 20));
// The optional type params: passed values are serialized, omitted ones are dropped.
await scenario("get_activities_with_types", () => loggedIn().getActivities(10, 5, "running", "trail_running"));
await scenario("get_activity", () => loggedIn().getActivity({ activityId: 123 }));
// 0 is falsy in JavaScript, so the original throws before any request is sent.
await scenario("get_activity_missing", () => loggedIn().getActivity({ activityId: 0 }));
await scenario("count_activities", () => loggedIn().countActivities());

// ---- activity download and delete (full-port step 03) ---------------------------
// The download returns nothing, so the golden records the written file instead:
// byte-identical is what the port must produce for the same answer.
const downloadGolden = async (type) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "gc-golden-"));
  await loggedIn().downloadOriginalActivityData({ activityId: 123 }, dir, type);
  return { written_base64: fs.readFileSync(path.join(dir, `123.${type}`)).toString("base64") };
};
await scenario("download_tcx", () => downloadGolden("tcx"));
await scenario("download_gpx", () => downloadGolden("gpx"));
await scenario("download_kml", () => downloadGolden("kml"));
await scenario("download_zip", () => downloadGolden("zip"));
// A missing directory is created first (one level), like the original's utils.
let missing = 0;
const freshMissingDir = () => path.join(os.tmpdir(), `gc-golden-missing-${++missing}`);
await scenario("download_missing_dir", async () => {
  const dir = freshMissingDir();
  await loggedIn().downloadOriginalActivityData({ activityId: 123 }, dir, "zip");
  const created = fs.existsSync(dir);
  fs.rmSync(dir, { recursive: true, force: true });
  return { dir_created: created };
});
// The falsy check fires before anything; the invalid type after the dir is made.
const DL_DIR = fs.mkdtempSync(path.join(os.tmpdir(), "gc-golden-"));
await scenario("download_activity_missing", () => loggedIn().downloadOriginalActivityData({}, DL_DIR, "zip"));
await scenario("download_invalid_type", async () => {
  const dir = freshMissingDir();
  let error;
  try {
    await loggedIn().downloadOriginalActivityData({ activityId: 123 }, dir, "fit");
  } catch (e) {
    error = e.message;
  } finally {
    var created = fs.existsSync(dir);
    fs.rmSync(dir, { recursive: true, force: true });
  }
  return { thrown: error, dir_created: created };
});
await scenario("delete_activity", () => loggedIn().deleteActivity({ activityId: 123 }));
await scenario("delete_activity_missing", () => loggedIn().deleteActivity({ activityId: 0 }));

// ---- uploadActivity (full-port step 04) ----------------------------------------
// gpx and tcx fixtures: their part Content-Type is form-data's mime.lookup of the
// file name (fact 12 covered .fit only).
const gpxFixture = path.join(OUT, "fixtures", "upload_tiny.gpx");
fs.writeFileSync(gpxFixture, "<gpx><trk><name>Tiny</name></trk></gpx>");
const tcxFixture = path.join(OUT, "fixtures", "upload_tiny.tcx");
fs.writeFileSync(tcxFixture, "<TrainingCenterDatabase><Activities/></TrainingCenterDatabase>");
// The URL uses the given format, not the lowercased one: `.GPX` stays upper case.
await scenario("upload_upper_gpx", () => loggedIn().uploadActivity(gpxFixture, "GPX"));
await scenario("upload_tcx", () => loggedIn().uploadActivity(tcxFixture, "tcx"));
// `''` is falsy, so the detected format is the file extension — with its dot — and
// the check always fails. `zip` is just not an upload type. Neither sends anything.
await scenario("upload_empty_format", () => loggedIn().uploadActivity(UPLOAD, ""));
await scenario("upload_invalid_format", () => loggedIn().uploadActivity(UPLOAD, "zip"));
// A missing file: the read stream fails while the request is being sent.
await scenario("upload_missing_file", () =>
  withTimeout(loggedIn().uploadActivity(path.join(OUT, "fixtures", "nope.fit"), "fit"), 1500),
);

// ---- workouts: read and delete (full-port step 06) ----------------------------
await scenario("get_workouts", () => loggedIn().getWorkouts(0, 20));
// start and limit are required in the signature but nothing checks them: undefined is dropped.
await scenario("get_workouts_no_params", () => loggedIn().getWorkouts(undefined, undefined));
await scenario("get_workout_detail", () => loggedIn().getWorkoutDetail({ workoutId: "9001" }));
// The id is a string: "0" is truthy and goes through; "" is falsy and is rejected.
await scenario("get_workout_detail_zero_string", () => loggedIn().getWorkoutDetail({ workoutId: "0" }));
await scenario("get_workout_detail_missing", () => loggedIn().getWorkoutDetail({ workoutId: "" }));
await scenario("delete_workout", () => loggedIn().deleteWorkout({ workoutId: "9001" }));
// deleteWorkout's error text differs from getWorkoutDetail's.
await scenario("delete_workout_missing", () => loggedIn().deleteWorkout({ workoutId: "" }));

// ---- workouts: add (full-port step 07) ------------------------------------------
const Running = require("garmin-connect/dist/garmin/workouts/Running").default;
// distance is Math.round(meters): 10000.4 -> 10000, 42195.5 -> 42196, and ties go toward +Infinity.
await scenario("add_running_workout", () => loggedIn().addRunningWorkout("Easy 10k", 10000.4, "Steady"));
// An empty description is falsy: the default text is used. The key keeps its place (first).
await scenario("add_running_workout_default_description", () => loggedIn().addRunningWorkout("Tempo", 42195.5, ""));
await scenario("add_running_workout_negative_tie", () => loggedIn().addRunningWorkout("Back", -2.5, "x"));
// A distance of 0 (or an empty name) makes the Running invalid: the original does not
// reject it, it falls to the generic path and posts the instance's own enumerable keys.
await scenario("add_running_workout_zero_distance", () => loggedIn().addRunningWorkout("Zero", 0, "none"));
await scenario("add_workout_running_with_id", () => {
  const r = new Running();
  r.name = "With id";
  r.distance = 5000;
  r.workoutId = 77;
  return loggedIn().addWorkout(r);
});
const detail = () => ({
  workoutId: 5,
  ownerId: 6,
  updatedDate: "2026-01-01",
  createdDate: "2026-01-01",
  author: { userProfilePk: 1 },
  workoutName: "Hills",
  sportType: { sportTypeId: 1, sportTypeKey: "running" },
  workoutSegments: [{ workoutSteps: [{ endConditionValue: 3.0, targetValueOne: 1.5, workoutId: 8 }] }],
  description: "",
});
await scenario("add_workout_detail", () => loggedIn().addWorkout(detail()));
// No description key: the default is appended at the end.
await scenario("add_workout_detail_no_description", () => {
  const d = detail();
  delete d.description;
  return loggedIn().addWorkout(d);
});
await scenario("add_workout_detail_null_description", () => loggedIn().addWorkout({ ...detail(), description: null }));
await scenario("add_workout_detail_kept_description", () => loggedIn().addWorkout({ ...detail(), description: "mine" }));
// A falsy description that is not last keeps its position when the default replaces it.
await scenario("add_workout_detail_description_first", () => loggedIn().addWorkout({ description: "", workoutName: "First", workoutId: 1 }));
await scenario("add_workout_missing", () => loggedIn().addWorkout(undefined));
await scenario("add_workout_null", () => loggedIn().addWorkout(null));

// ---- steps and heart rate (full-port step 09) -----------------------------------
// With no date the original uses `new Date()`, which is frozen at 2025-12-10T00:00:00Z here.
await scenario("get_steps", () => loggedIn().getSteps());
await scenario("get_steps_given_date", () => loggedIn().getSteps(new Date("2025-12-09T12:00:00Z")));
await scenario("get_steps_not_found", () => loggedIn().getSteps(new Date("2025-12-08T12:00:00Z")));
// A non-list answer is an engine TypeError in the original (`days.find is not a function`).
await scenario("get_steps_not_array", () => loggedIn().getSteps());
await scenario("get_steps_500", () => loggedIn().getSteps());
await scenario("get_heart_rate", () => loggedIn().getHeartRate());
await scenario("get_heart_rate_given_date", () => loggedIn().getHeartRate(new Date("2025-12-09T23:30:00Z")));
await scenario("get_heart_rate_500", () => loggedIn().getHeartRate());

// ---- sleep (full-port step 10) -----------------------------------------------------
await scenario("get_sleep_data", () => loggedIn().getSleepData());
await scenario("get_sleep_data_given_date", () => loggedIn().getSleepData(new Date("2025-12-09T23:30:00Z")));
await scenario("get_sleep_data_empty", () => loggedIn().getSleepData());
await scenario("get_sleep_data_500", () => loggedIn().getSleepData());
await scenario("get_sleep_duration", () => loggedIn().getSleepDuration());
await scenario("get_sleep_duration_given_date", () => loggedIn().getSleepDuration(new Date("2025-12-09T23:30:00Z")));
await scenario("get_sleep_duration_no_dto", () => loggedIn().getSleepDuration());
await scenario("get_sleep_duration_missing_end", () => loggedIn().getSleepDuration());
// A null timestamp is not undefined, so it passes the check and counts as 0.
await scenario("get_sleep_duration_null_start", () => loggedIn().getSleepDuration());
// Strings are numbers to the subtraction: blank is 0, text is NaN (which prints as null).
await scenario("get_sleep_duration_blank_start", () => loggedIn().getSleepDuration());
await scenario("get_sleep_duration_text_start", () => loggedIn().getSleepDuration());
await scenario("get_sleep_duration_empty", () => loggedIn().getSleepDuration());
await scenario("get_sleep_duration_500", () => loggedIn().getSleepDuration());

// ---- weight (full-port step 11) ------------------------------------------------------
await scenario("get_daily_weight_data", () => loggedIn().getDailyWeightData());
await scenario("get_daily_weight_data_given_date", () => loggedIn().getDailyWeightData(new Date("2025-12-09T23:30:00Z")));
await scenario("get_daily_weight_data_empty", () => loggedIn().getDailyWeightData());
await scenario("get_daily_weight_data_500", () => loggedIn().getDailyWeightData());
await scenario("get_daily_weight_in_pounds", () => loggedIn().getDailyWeightInPounds());
await scenario("get_daily_weight_in_pounds_zero", () => loggedIn().getDailyWeightInPounds());
await scenario("get_daily_weight_in_pounds_no_total_average", () => loggedIn().getDailyWeightInPounds());
await scenario("get_daily_weight_in_pounds_string", () => loggedIn().getDailyWeightInPounds());
await scenario("get_daily_weight_in_pounds_500", () => loggedIn().getDailyWeightInPounds());
await scenario("update_weight_makassar_whole", () => loggedIn().updateWeight(new Date("2025-12-09T23:30:00.123Z"), 176, "Asia/Makassar"));
await scenario("update_weight_new_york_fraction", () => loggedIn().updateWeight(new Date("2025-12-10T04:05:06.789Z"), 176.4, "America/New_York"));
await scenario("update_weight_default_date", () => loggedIn().updateWeight(undefined, 150.25, "UTC"));
await scenario("update_weight_nan", () => loggedIn().updateWeight(new Date("2025-12-10T04:05:06.789Z"), NaN, "UTC"));
// An unknown zone throws before any request is made.
await scenario("update_weight_bad_zone", () => loggedIn().updateWeight(new Date("2025-12-10T04:05:06.789Z"), 150, "Mars/Base"));
await scenario("update_weight_500", () => loggedIn().updateWeight(new Date("2025-12-10T04:05:06.789Z"), 150, "UTC"));

// ---- hydration (full-port step 12) -----------------------------------------------------
await scenario("get_daily_hydration", () => loggedIn().getDailyHydration());
await scenario("get_daily_hydration_given_date", () => loggedIn().getDailyHydration(new Date("2025-12-09T23:30:00Z")));
// A zero (or missing) valueInML is falsy, so it is an error, not 0 oz.
await scenario("get_daily_hydration_zero", () => loggedIn().getDailyHydration());
await scenario("get_daily_hydration_no_value", () => loggedIn().getDailyHydration());
await scenario("get_daily_hydration_string", () => loggedIn().getDailyHydration());
await scenario("get_daily_hydration_true", () => loggedIn().getDailyHydration());
await scenario("get_daily_hydration_exp", () => loggedIn().getDailyHydration());
await scenario("get_daily_hydration_text", () => loggedIn().getDailyHydration());
await scenario("get_daily_hydration_empty", () => loggedIn().getDailyHydration());
await scenario("get_daily_hydration_500", () => loggedIn().getDailyHydration());
await scenario("update_hydration_16oz", () => loggedIn().updateHydrationLogOunces(new Date("2025-12-10T04:05:06.789Z"), 16));
await scenario("update_hydration_fraction", () => loggedIn().updateHydrationLogOunces(new Date("2025-12-09T23:30:00.123Z"), 12.5));
await scenario("update_hydration_default_date", () => loggedIn().updateHydrationLogOunces(undefined, 8));
await scenario("update_hydration_zero", () => loggedIn().updateHydrationLogOunces(new Date("2025-12-10T04:05:06.789Z"), 0));
await scenario("update_hydration_nan", () => loggedIn().updateHydrationLogOunces(new Date("2025-12-10T04:05:06.789Z"), undefined));
// A profile without profileId drops the key (JSON.stringify skips undefined); null stays.
await scenario("update_hydration_no_profile_id", () => loggedIn().updateHydrationLogOunces(new Date("2025-12-10T04:05:06.789Z"), 16));
await scenario("update_hydration_null_profile_id", () => loggedIn().updateHydrationLogOunces(new Date("2025-12-10T04:05:06.789Z"), 16));
await scenario("update_hydration_profile_500", () => loggedIn().updateHydrationLogOunces(new Date("2025-12-10T04:05:06.789Z"), 16));
await scenario("update_hydration_put_500", () => loggedIn().updateHydrationLogOunces(new Date("2025-12-10T04:05:06.789Z"), 16));

// ---- golf (full-port step 13) ---------------------------------------------------------
await scenario("get_golf_summary", () => loggedIn().getGolfSummary());
await scenario("get_golf_summary_empty", () => loggedIn().getGolfSummary());
await scenario("get_golf_summary_500", () => loggedIn().getGolfSummary());
await scenario("get_golf_scorecard", () => loggedIn().getGolfScorecard(123456789012));
await scenario("get_golf_scorecard_empty", () => loggedIn().getGolfScorecard(123456789012));
await scenario("get_golf_scorecard_500", () => loggedIn().getGolfScorecard(123456789012));

// The original's bug: a failed refresh leaves the module-global `isRefreshing`
// set, so the next 401 waits forever. Recorded so the Rust port's intended
// difference is documented by evidence. Must run LAST: it poisons the module.
await scenario("get_401_refresh_fails", async () => {
  const gc = loggedIn("AT_EXPIRED");
  let first;
  try {
    await gc.get(`${API}/test/resource`);
    first = "ok";
  } catch (e) {
    first = `error: ${e.message}`;
  }
  let second;
  try {
    await withTimeout(loggedIn("AT_EXPIRED").get(`${API}/test/resource`), 1500);
    second = "ok";
  } catch (e) {
    second = `error: ${e.message}`;
  }
  return { first_call: first, second_call: second, exchange_calls: exchangeCalls };
});

// ---- token files --------------------------------------------------------------
{
  reseed();
  mode = "login_ok";
  log = [];
  const origLog = console.log;
  console.log = () => {};
  const gc = newGc();
  await gc.login();
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "gc-golden-"));
  gc.exportTokenToFile(dir);
  console.log = origLog;
  const files = Object.fromEntries(fs.readdirSync(dir).sort().map((f) => [f, fs.readFileSync(path.join(dir, f), "utf8")]));
  fs.mkdirSync(path.join(OUT, "export_token_files"), { recursive: true });
  for (const [f, c] of Object.entries(files)) fs.writeFileSync(path.join(OUT, "export_token_files", f), c);
  fs.rmSync(dir, { recursive: true });
}

// ---- OAuth1 signing vectors -----------------------------------------------------
{
  const OAuth = require("oauth-1.0a");
  const crypto = require("node:crypto");
  const qs = require("qs");
  const client = (nonce, ts) => {
    const o = new OAuth({
      consumer: { key: "CK", secret: "CS" },
      signature_method: "HMAC-SHA1",
      hash_function: (base, key) => crypto.createHmac("sha1", key).update(base).digest("base64"),
    });
    o.getNonce = () => nonce;
    o.getTimeStamp = () => ts;
    return o;
  };
  const token = { key: "OT1", secret: "OS1" };
  const cases = [
    { name: "preauthorized_get_with_query", request: { url: `${API}/oauth-service/oauth/preauthorized?ticket=ST-TICKET-1&login-url=https%3A%2F%2Fsso.garmin.com%2Fsso%2Fembed&accepts-mfa-tokens=true`, method: "GET" }, token: null },
    { name: "exchange_post_no_body_with_token", request: { url: `${API}/oauth-service/oauth/exchange/user/2.0`, method: "POST", data: null }, token },
    { name: "get_no_query_no_token", request: { url: `${API}/a/b`, method: "GET" }, token: null },
    { name: "get_query_with_token", request: { url: `${API}/a/b?z=1&a=2&a=1`, method: "GET" }, token },
    { name: "special_characters", request: { url: `${API}/a/b?q=a+b%20c~d*e'f!g(h)`, method: "GET" }, token },
    { name: "repeated_key_empty_first_value", request: { url: `${API}/a/b?k=&k=2&m=1&m=&m=3`, method: "GET" }, token },
    { name: "second_question_mark", request: { url: `${API}/a/b?x=1?y=2&z=3`, method: "GET" }, token },
    { name: "post_with_form_data", request: { url: `${API}/a/b`, method: "POST", data: { status: "Hello Ladies + Gentlemen, a signed OAuth request!", include_entities: true } }, token },
  ];
  const vectors = cases.map((c, i) => {
    const nonce = `nonce${i}ABCDEFGHIJKLMNOPQRSTUVWXYZabcd`.slice(0, 32);
    const ts = 1765324800 + i;
    const o = client(nonce, ts);
    // authorize() writes the URL's query params into request.data (mergeObject mutates
    // its first argument), so keep the input as it was before signing.
    const input = structuredClone(c.request);
    const authorized = c.token ? o.authorize(c.request, c.token) : o.authorize(c.request);
    return {
      name: c.name,
      consumer: { key: "CK", secret: "CS" },
      token: c.token,
      request: input,
      nonce,
      timestamp: ts,
      authorize: authorized,
      header: o.toHeader(authorized).Authorization,
      query: qs.stringify(authorized),
    };
  });
  // nonce/timestamp exactly as the real library makes them (length, alphabet, units)
  const real = new OAuth({ consumer: { key: "CK", secret: "CS" } });
  const sample = { nonce_length: real.nonce_length, nonce_example_shape: /^[A-Za-z0-9]+$/.test(real.getNonce()), timestamp_is_seconds: String(real.getTimeStamp()).length === 10 };
  fs.writeFileSync(path.join(OUT, "oauth1_vectors.json"), JSON.stringify({ versions: VERSIONS, nonce_rules: sample, vectors }, null, 2) + "\n");
  console.log(`oauth1_vectors: ${vectors.length} vectors`);
}

// ---- date helpers in other process time zones (full-port step 09) -----------------
{
  const { execFileSync } = await import("node:child_process");
  const runs = [];
  for (const tz of ["UTC", "Asia/Makassar", "America/New_York"]) {
    const out = execFileSync(process.execPath, [path.join(HERE, "dates.cjs")], { env: { ...process.env, TZ: tz }, cwd: HERE });
    runs.push(JSON.parse(out.toString()));
  }
  fs.writeFileSync(path.join(OUT, "dates.json"), JSON.stringify({ versions: VERSIONS, runs }, null, 2) + "\n");
  console.log(`dates: ${runs.length} runs`);
}

// ---- OAuth2 expiry fields in other time zones ------------------------------------
{
  const { execFileSync } = await import("node:child_process");
  const runs = [];
  for (const tz of ["UTC", "Asia/Makassar"]) {
    for (const nowMs of [NOW_MS, NOW_MS + 123]) {
      const out = execFileSync(process.execPath, [path.join(HERE, "expiry.cjs"), String(nowMs)], {
        env: { ...process.env, TZ: tz },
        cwd: HERE,
      });
      runs.push(JSON.parse(out.toString()));
    }
  }
  fs.writeFileSync(path.join(OUT, "oauth2_expiry.json"), JSON.stringify({ versions: VERSIONS, runs }, null, 2) + "\n");
  console.log(`oauth2_expiry: ${runs.length} runs`);
}

// ---- countActivities endDate in other time zones (full-port step 02) -------------
{
  const { execFileSync } = await import("node:child_process");
  const runs = [];
  for (const tz of ["UTC", "Asia/Makassar"]) {
    // 23:00Z the day before the frozen date, and 16:00Z (= midnight in Makassar).
    for (const nowMs of [NOW_MS - 3600000, NOW_MS + 57600000]) {
      const out = execFileSync(process.execPath, [path.join(HERE, "count_format.cjs"), String(nowMs)], {
        env: { ...process.env, TZ: tz },
        cwd: HERE,
      });
      runs.push(JSON.parse(out.toString()));
    }
  }
  fs.writeFileSync(path.join(OUT, "count_end_date.json"), JSON.stringify({ versions: VERSIONS, runs }, null, 2) + "\n");
  console.log(`count_end_date: ${runs.length} runs`);
}

server.close();
process.exit(0);
