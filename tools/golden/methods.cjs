// Writes ../../tests/golden/methods.json: every method of the original's GarminConnect class
// (from the pinned garmin-connect 1.6.2), for the method-coverage test.
//   node tools/golden/methods.cjs
const fs = require("node:fs");
const path = require("node:path");
const { GarminConnect } = require("garmin-connect");
const names = Object.getOwnPropertyNames(GarminConnect.prototype).sort();
fs.writeFileSync(path.join(__dirname, "../../tests/golden/methods.json"), JSON.stringify(names, null, 2) + "\n");
console.log(names.length, names.join(" "));
