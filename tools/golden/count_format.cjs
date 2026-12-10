// Prints the `endDate` countActivities sends: luxon's DateTime.now().toFormat('yyyy-MM-dd')
// at the millisecond in argv[2], under the TZ this process was started with.
// Called by capture.mjs once per TZ, like expiry.cjs.
const { DateTime } = require("luxon");
const nowMs = Number(process.argv[2]);
Date.now = () => nowMs;
const RealDate = Date;
globalThis.Date = class extends RealDate {
  constructor(...args) {
    super(...(args.length ? args : [nowMs]));
  }
  static now() {
    return nowMs;
  }
};
process.stdout.write(
  JSON.stringify({ tz: process.env.TZ, now_ms: nowMs, end_date: DateTime.now().toFormat("yyyy-MM-dd") }),
);
