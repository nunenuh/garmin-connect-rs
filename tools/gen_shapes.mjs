// Generates src/types/metrics.rs (serde structs) and tests/golden/metrics_fixtures.json (one
// synthetic response per root type) from the shapes `examples/probe.rs` writes to
// tools/shapes (key names and JSON kinds only, never values).
//
//   PROBE_SHAPES_DIR=tools/shapes cargo run --example probe     # read-only; refresh shapes
//   node tools/gen_shapes.mjs
//
// Rules are the same as tools/gen_types.mjs: every field is `Option<T>` with `default` and
// `skip_serializing_if`, `number` is `serde_json::Number`, a nested object becomes its own
// struct named `<Root><Field>`, a scalar in a list is an `Option` (a series can have gaps), a `null`, mixed or id-keyed field is a `Value`, and every
// struct keeps unknown keys in `extra`.
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const shapes_dir = join(root, "tools/shapes");

// root type name -> shape file (a list root is the type of one item)
const ROOTS = {
  HrvData: "hrv_service_hrv_date",
  StressData: "wellness_service_wellness_dailyStress_date",
  BodyBatteryDay: "wellness_service_wellness_bodyBattery_reports_daily",
  BodyBatteryEvent: "wellness_service_wellness_bodyBattery_events_date",
  RespirationData: "wellness_service_wellness_daily_respiration_date",
  Spo2Data: "wellness_service_wellness_daily_spo2_date",
  HealthStatus: "healthstatus_service_healthstatus_summary_date",
  TrainingReadiness: "metrics_service_metrics_trainingreadiness_date",
  TrainingStatus: "metrics_service_metrics_trainingstatus_aggregated_date",
  DailyTrainingStatus: "metrics_service_metrics_trainingstatus_daily_date",
  TrainingLoadBalance: "metrics_service_metrics_trainingloadbalance_latest_date",
  MaxMetricsLatest: "metrics_service_metrics_maxmet_latest_date",
  RacePredictions: "metrics_service_metrics_racepredictions_latest_name",
  EnduranceScore: "metrics_service_metrics_endurancescore",
  HillScore: "metrics_service_metrics_hillscore",
  FitnessAge: "fitnessage_service_fitnessage_v2_date",
  HeartRateZones: "biometric_service_heartRateZones",
  PowerZone: "biometric_service_powerZones_sports_all",
  CyclingFtp: "biometric_service_biometric_latestFunctionalThresholdPower_CYCLING",
  LactateThreshold: "biometric_service_biometric_latestLactateThreshold",
  // activity detail (v0.6.0). Splits and laps share a shape, so they share `ActivityLaps`; so do
  // the heart rate and power time in zones (`ActivityZoneTime`). The details, weather and laps
  // come from an activity with GPS and the exercise sets from a strength activity, which have
  // the richer shapes.
  ActivitySummary: ["activitylist_service_activities_search_activities", "activitylist_service_activities_gear_gear"],
  ActivityDetails: "activity_service_activity_gps_details",
  ActivityLaps: "activity_service_activity_gps_laps",
  ActivityTypedSplits: "activity_service_activity_gps_typedsplits",
  ActivitySplitSummaries: "activity_service_activity_gps_split_summaries",
  ActivityWeather: "activity_service_activity_gps_weather",
  ActivityZoneTime: "activity_service_activity_strength_hrTimeInZones",
  ActivityExerciseSets: "activity_service_activity_strength_exerciseSets",
  ActivityGear: "gear_service_gear_filterGear",
  ActivityType: "activity_service_activity_activityTypes",
  ActivityEventType: "activity_service_activity_eventTypes",
  PersonalRecord: "personalrecord_service_personalrecord_prs_name",
  // wellness summaries and ranges (v0.7.0). The daily and weekly series share one entry type
  // each: the shapes of the series are merged, so a field is present only in the series that has
  // it.
  UserSummary: "usersummary_service_usersummary_daily_name",
  FloorsData: "wellness_service_wellness_floorsChartData_daily_date",
  MovementInterval: "wellness_service_wellness_dailySummaryChart_name",
  DailyStatEntry: [
    "usersummary_service_stats_steps_daily_start_date",
    "usersummary_service_stats_stress_daily_start_date",
    "usersummary_service_stats_hydration_daily_start_date",
    "usersummary_service_stats_im_daily_start_date",
    "usersummary_service_stats_calories_daily_start_date",
    "usersummary_service_stats_floors_daily_start_date",
    "usersummary_service_stats_bodybattery_daily_start_date",
    "usersummary_service_stats_respiration_daily_start_date",
  ],
  WeeklyStatEntry: [
    "usersummary_service_stats_steps_weekly_date_4",
    "usersummary_service_stats_stress_weekly_date_4",
    "usersummary_service_stats_floors_weekly_date_4",
    "usersummary_service_stats_calories_weekly_date_4",
    "usersummary_service_stats_hydration_weekly_date_4",
    "usersummary_service_stats_im_weekly_start_date",
    "usersummary_service_stats_steps_monthly_date_3",
  ],
  SleepStats: "sleep_service_stats_sleep_daily_start_date",
  WeighIns: "weight_service_weight_dateRange",
  BodyComposition: "weight_service_weight_range_start_date",
  LatestWeight: "weight_service_weight_latest",
  BloodPressure: "bloodpressure_service_bloodpressure_range_start_date",
  ActivityStatsEntry: "fitnessstats_service_activity",
  RhrDaily: "userstats_service_wellness_daily_name",
  // account objects (v0.9.0). Shapes recorded only where the probe account had something to
  // answer: the goals, plans, ad hoc history and in-progress or completed challenge lists were
  // empty, so those stay a `Value`.
  GearStats: "gear_service_gear_stats_gear",
  GearActivityType: "gear_service_gear_user__profileId__activityTypes",
  Device: ["device_service_deviceregistration_devices", "device_service_deviceregistration_devices_device"],
  DeviceSettings: "device_service_deviceservice_device_info_settings_device",
  DeviceSyncStatus: "device_service_deviceservice_user_device_device",
  LastUsedDevice: "device_service_deviceservice_mylastused",
  Badge: ["badge_service_badge_earned", "badge_service_badge_available"],
  BadgeChallenge: ["badgechallenge_service_badgeChallenge_available", "badgechallenge_service_virtualChallenge_available"],
  CalendarYear: "calendar_service_year_2026",
  CalendarMonth: "calendar_service_year_2026_month_10",
  CalendarWeek: "calendar_service_year_2026_month_11_day_5_start_1",
  TrainingPlans: "trainingplan_service_trainingplan_plans",
  Course: ["course_service_course", "course_service_course_owner_name"],
  MenstrualCalendar: "periodichealth_service_menstrualcycle_calendar_start_date",
  FoodLogs: "nutrition_service_food_logs_date",
  Meals: "nutrition_service_meals_date",
  // not probed as one answer: `get_sleep_scores` picks three fields out of the sleep stats
  SleepScore: {
    object: { calendarDate: "string", sleepScore: "number", sleepScoreQuality: "string" },
  },
  // not probed as one answer: `get_adjacent_activities` puts two answers side by side
  AdjacentActivities: {
    object: {
      previous: { object: { activityId: "number" } },
      next: { object: { activityId: "number" } },
    },
  },
};

const KEYWORDS = new Set(["as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where", "while", "async", "await", "dyn", "abstract", "become", "box", "do", "final", "macro", "override", "priv", "typeof", "unsized", "virtual", "yield", "try"]);

function snake(name) {
  let s = name
    .replace(/([a-z0-9])([A-Z])/g, "$1_$2")
    .replace(/([A-Z]+)([A-Z][a-z])/g, "$1_$2")
    .toLowerCase()
    .replace(/[^a-z0-9_]/g, "_");
  if (/^[0-9]/.test(s)) s = "_" + s;
  return s;
}
const pascal = (s) => s.replace(/(^|[^A-Za-z0-9])([A-Za-z0-9])/g, (_, __, c) => c.toUpperCase());

/** Merge two shapes of the same position: `null` gives way, objects take the union of keys. */
function merge(a, b) {
  if (JSON.stringify(a) === JSON.stringify(b)) return a;
  if (a === "null") return b;
  if (b === "null") return a;
  if (a === "emptylist" && b.list) return b;
  if (b === "emptylist" && a.list) return a;
  if (typeof a === "object" && typeof b === "object") {
    if (a.object && b.object) {
      const out = { ...a.object };
      for (const [k, v] of Object.entries(b.object)) out[k] = k in out ? merge(out[k], v) : v;
      return { object: out };
    }
    if (a.list && b.list) return { list: merge(a.list, b.list) };
    if (a.map && b.map) return { map: merge(a.map, b.map) };
  }
  return "mixed";
}

/** A root's shape: one file, several files merged (series that share a type), or inline. */
function load(file) {
  if (typeof file !== "string" && !Array.isArray(file)) return file;
  const shapes = [].concat(file)
    .map((f) => JSON.parse(readFileSync(join(shapes_dir, `${f}.json`), "utf8")))
    .filter((sh) => sh !== "emptylist");
  // a list answer and the answer for one item (devices and one device) share the item's type
  if (shapes.some((sh) => sh.list) && shapes.some((sh) => sh.object)) {
    return shapes.map((sh) => sh.list ?? sh).reduce(merge);
  }
  return shapes.reduce(merge);
}

const structs = []; // { name, fields: [{ key, ident, ty, shape }] }

/** Objects keyed by an open set (here the activity type): a `Value`, not a struct per key seen. */
const OPEN_KEYED = new Set(["ActivityStatsEntryStats"]);

/** The Rust type of a shape; nested objects are hoisted into `structs`. */
function typeOf(shape, name) {
  if (typeof shape === "string") {
    return { number: "Number", string: "String", bool: "bool" }[shape] ?? (shape === "emptylist" ? "Vec<Value>" : "Value");
  }
  if (shape.object) {
    if (OPEN_KEYED.has(name)) return "Value";
    build(name, shape.object);
    return name;
  }
  if (shape.list) {
    // a number, string or bool inside a list may be null (a gap in a series): `Option` keeps it
    const item = typeOf(shape.list, name);
    return `Vec<${["Number", "String", "bool"].includes(item) ? `Option<${item}>` : item}>`;
  }
  return "Value"; // map keyed by ids
}

function build(name, object) {
  const used = new Set(["extra"]);
  const fields = [];
  for (const [key, shape] of Object.entries(object)) {
    let ident = snake(key);
    while (used.has(ident)) ident += "_";
    used.add(ident);
    fields.push({ key, ident: KEYWORDS.has(ident) ? `r#${ident}` : ident, ty: typeOf(shape, name + pascal(key)), shape });
  }
  structs.push({ name, fields });
}

const fixtures = {};
let n = 0;
function sample(shape) {
  if (typeof shape === "string") {
    if (shape === "number") return n++ % 2 === 0 ? 1 + (n % 7) : 1.5 + (n % 7);
    if (shape === "string") return "s";
    if (shape === "bool") return true;
    if (shape === "emptylist") return [];
    return "x"; // mixed
  }
  if (shape.object) {
    const out = {};
    for (const [k, v] of Object.entries(shape.object)) if (v !== "null") out[k] = sample(v);
    return out;
  }
  if (shape.list) return [sample(shape.list)];
  return { "1111": 1 };
}

for (const [name, file] of Object.entries(ROOTS)) {
  const shape = load(file);
  const item = shape.list ?? shape;
  if (!item.object) throw new Error(`${file}: root is not an object`);
  build(name, item.object);
  fixtures[name] = { list: !!shape.list, body: shape.list ? [sample(item)] : sample(item) };
}

let out = `// @generated by tools/gen_shapes.mjs from the shapes in tools/shapes (read-only probes of a real
// account: key names and kinds, no values). Do not edit by hand: change the generator or
// refresh the shapes and run \`node tools/gen_shapes.mjs\`.
//
// Every field is optional. \`number\` is \`serde_json::Number\`; a field that is always null, of
// mixed kinds or keyed by ids is a \`Value\`. A \`null\` from the server reads as absent and is
// not written back. Unknown keys are kept in \`extra\`.
#![allow(missing_docs)]

use super::UnknownFields;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value};

`;
for (const s of structs.sort((a, b) => a.name.localeCompare(b.name))) {
  out += `#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]\n#[non_exhaustive]\npub struct ${s.name} {\n`;
  for (const f of s.fields) {
    out += `    #[serde(rename = ${JSON.stringify(f.key)}, default, skip_serializing_if = "Option::is_none")]\n    pub ${f.ident}: Option<${f.ty}>,\n`;
  }
  out += `    /// Keys the shape does not know.\n    #[serde(flatten)]\n    pub extra: Map<String, Value>,\n}\n\n`;
  out += `impl super::sealed::Sealed for ${s.name} {}\n\n`;
  out += `impl UnknownFields for ${s.name} {\n    fn unknown_fields(&self) -> usize {\n        self.extra.len()${s.fields.map((f) => `\n            + self.${f.ident}.unknown_fields()`).join("")}\n    }\n}\n\n`;
}
writeFileSync(join(root, "src/types/metrics.rs"), out);
writeFileSync(join(root, "tests/golden/metrics_fixtures.json"), JSON.stringify(fixtures, null, 2) + "\n");
console.log(`${structs.length} structs, ${Object.keys(fixtures).length} roots`);
