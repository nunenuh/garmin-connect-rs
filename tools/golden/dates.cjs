// Runs garmin-connect 1.6.2's DateUtils in the TZ this process was started with.
// Called by capture.mjs once per TZ; writes JSON to stdout.
const { toDateString, getLocalTimestamp, calculateTimeDifference } = require("garmin-connect/dist/garmin/common/DateUtils.js");
const instants = [
  "2025-12-10T00:00:00.000Z", "2025-12-10T12:34:56.789Z", "2025-12-31T23:59:59.999Z", "2024-02-29T23:30:00.000Z",
  // America/New_York: spring forward (2025-03-09 07:00Z) and fall back (2025-11-02 06:00Z)
  "2025-03-09T02:30:00.000Z", "2025-03-09T06:59:59.000Z", "2025-03-09T07:00:00.000Z",
  "2025-11-02T01:30:00.000Z", "2025-11-02T05:30:00.000Z", "2025-11-02T06:30:00.000Z",
  // Europe/London: spring forward (2025-03-30 01:00Z)
  "2025-03-30T00:59:59.000Z", "2025-03-30T01:00:00.000Z", "2025-10-26T00:30:00.000Z",
  // Australia/Lord_Howe (30-minute DST)
  "2025-10-04T15:30:00.000Z",
];
const zones = ["UTC", "Asia/Makassar", "America/New_York", "Asia/Kolkata", "Australia/Lord_Howe", "Europe/London", "Mars/Phobos"];
const cases = instants.map((iso) => {
  const d = new Date(iso);
  const local = {};
  for (const z of zones) {
    try {
      local[z] = { ok: getLocalTimestamp(d, z) };
    } catch (e) {
      local[z] = { error: `${e.name}: ${e.message}` };
    }
  }
  return { iso, date_string: toDateString(d), local };
});
const diffs = [[0, 3600000], [0, 5400000], [0, 59999], [1000, 0], [0, 90000 * 1000], [28800000, 31500000], [0, -90000], [5, 5]].map(([a, b]) => ({
  start: a, end: b, result: calculateTimeDifference(a, b),
}));
process.stdout.write(JSON.stringify({ tz: process.env.TZ, zones, cases, diffs }));
