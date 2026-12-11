// Generates src/types/generated.rs (serde structs) and tests/golden/typed_fixtures.json
// (one synthetic response per root type, built from the declared keys) from the
// TypeScript declarations of the pinned garmin-connect 1.6.2.
//
//   node tools/gen_types.mjs
//
// Rules (see the PR for step 14):
// - every field is `Option<T>` with `default` and `skip_serializing_if`, so a response that
//   lacks a declared field still loads;
// - TS `number` is `serde_json::Number` (keeps `82` and `80000.5` as the server wrote them);
// - TS `unknown`, `any`, `null`, `Date`, `Record<..>`, `[]`, inline unions of non-null types
//   and anything the generator cannot name are `serde_json::Value`;
// - a nested inline object type becomes its own struct, named `<Parent><Field>`;
// - `T | null` is `Option<T>`: a `null` from the server reads as absent and is left out when
//   written back (the `Value`-returning methods stay lossless);
// - every struct keeps unknown keys in `extra` (`#[serde(flatten)]`).
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const dist = join(root, "tools/golden/node_modules/garmin-connect/dist/garmin");

// The roots are the types the facade's methods return, read from GarminConnect.d.ts. The
// file each one lives in is the one GarminConnect.d.ts imports it from.
const ROOTS = {
  "types.d.ts": ["IUserSettings", "ISocialProfile", "IWorkout", "IWorkoutDetail"],
  "types/activity.d.ts": ["IActivity"],
  "types/sleep.d.ts": ["SleepData"],
  "types/weight.d.ts": ["WeightData", "UpdateWeight"],
  "types/hydration.d.ts": ["WaterIntake"],
  "types/golf.d.ts": ["GolfSummary", "GolfScorecard"],
  "types/heartrate.d.ts": ["HeartRate"],
};

// Where a real account contradicts the declaration, the field is read as a plain `Value`
// (found by `cargo run --example typed` against a real account, 2026-12-10):
// - `HeartRate.heartRateValues` is declared as lists of `{timestamp, heartrate}`, but Garmin
//   sends `[timestamp, bpm]` pairs;
// - `ICountActivities` is declared as an object, but `countActivities` answers a list, so it
//   is not a root and `count_activities` has no typed variant.
const OVERRIDES = new Set(["HeartRate.heartRateValues"]);

const interfaces = new Map(); // name -> { fields: [{name, type, optional}], extends }
const aliases = new Map(); // name -> type text

function parseFile(file) {
  const lines = readFileSync(join(dist, file), "utf8").split("\n");
  const stack = []; // { name, fields, extends, fieldName? }
  const collected = [];
  for (const raw of lines) {
    const line = raw.trim();
    if (!line || line.startsWith("//")) continue;
    let m;
    if (stack.length === 0) {
      if ((m = line.match(/^(?:export )?type (\w+) = (.+);$/))) {
        aliases.set(m[1], m[2]);
      } else if ((m = line.match(/^(?:export )?interface (\w+)(?: extends (\w+))? \{$/))) {
        stack.push({ name: m[1], fields: [], extends: m[2] ?? null, top: true });
      }
      continue;
    }
    const cur = stack[stack.length - 1];
    if (line.startsWith("}")) {
      // `}`, `};`, or an inline array / nullable object type: `}[] | null;`
      const suffix = line.slice(1).replace(/;$/, "").trim();
      const done = stack.pop();
      done.suffix = suffix;
      if (done.top) {
        collected.push(done);
      } else {
        // an inline object type: the parent's field refers to the hoisted struct
        const parent = stack[stack.length - 1];
        const hoisted = { name: done.name, fields: done.fields, extends: null, top: false };
        collected.push(hoisted);
        parent.fields.find((f) => f.name === done.fieldName).type = done.name + done.suffix;
      }
      continue;
    }
    m = line.match(/^(?:readonly )?([A-Za-z_$][\w$]*|"[^"]+"|'[^']+')(\?)?: (.*)$/);
    if (!m) throw new Error(`${file}: cannot parse line: ${line}`);
    const fname = m[1].replace(/^["']|["']$/g, "");
    let type = m[3];
    if (type === "{") {
      const pascal = fname[0].toUpperCase() + fname.slice(1);
      cur.fields.push({ name: fname, type: "", optional: !!m[2] });
      stack.push({ name: cur.name + pascal, fields: [], extends: null, top: false, fieldName: fname, suffix: "" });
      continue;
    }
    if (type.endsWith("{")) {
      // `field: {` followed by `}[] | null` is not used in these files; fail loudly
      throw new Error(`${file}: unsupported inline type: ${line}`);
    }
    type = type.replace(/;$/, "");
    cur.fields.push({ name: fname, type, optional: !!m[2] });
  }
  if (stack.length) throw new Error(`${file}: unbalanced braces`);
  for (const c of collected) {
    // types.d.ts carries an older copy of IActivity; GarminConnect.d.ts imports the one in
    // types/activity.d.ts.
    if (file === "types.d.ts" && c.name.startsWith("IActivity")) continue;
    if (interfaces.has(c.name)) throw new Error(`duplicate interface ${c.name} (${file})`);
    interfaces.set(c.name, c);
  }
}

const FILES = ["types.d.ts", "types/activity.d.ts", "types/sleep.d.ts", "types/weight.d.ts", "types/hydration.d.ts", "types/golf.d.ts", "types/heartrate.d.ts"];
// `types.d.ts` and `types/index.d.ts` both exist; `import './types'` resolves the file first.
for (const f of FILES) parseFile(f);
// Aliases the second pass needs (GCActivityId, GCUserHash, ...) come from types.d.ts; the
// activity file declares its own.

/** The IR of a TS type: { kind: 'num'|'str'|'bool'|'value'|'ref'|'vec', ... }. */
function irOf(text, ctx) {
  let t = text.trim();
  const parts = t.split(/\s*\|\s*/);
  const nonNull = parts.filter((p) => p !== "null" && p !== "undefined");
  const nullable = nonNull.length !== parts.length;
  let ir;
  if (nonNull.length === 0) {
    ir = { kind: "value" };
  } else if (nonNull.length > 1) {
    ir = nonNull.every((p) => /^['"]/.test(p)) ? { kind: "str" } : { kind: "value" };
  } else {
    ir = baseIr(nonNull[0], ctx);
  }
  return { ...ir, nullable };
}

function baseIr(t, ctx) {
  if (t.endsWith("[]")) return { kind: "vec", of: irOf(t.slice(0, -2), ctx) };
  if (t === "number") return { kind: "num" };
  if (t === "string") return { kind: "str" };
  if (t === "boolean") return { kind: "bool" };
  if (["unknown", "any", "Date", "[]", "null", "object"].includes(t) || t.startsWith("Record<")) return { kind: "value" };
  if (aliases.has(t)) return irOf(aliases.get(t), ctx);
  if (interfaces.has(t)) return { kind: "ref", name: t };
  ctx.unresolved.add(t);
  return { kind: "value" };
}

function flatFields(name) {
  const i = interfaces.get(name);
  const own = i.fields;
  return i.extends ? [...flatFields(i.extends), ...own.filter((f) => !flatFields(i.extends).some((p) => p.name === f.name))] : own;
}

// ---- reachability ----------------------------------------------------------------------
const ctx = { unresolved: new Set() };
const reachable = new Map(); // name -> fields with ir
function visit(name) {
  if (reachable.has(name)) return;
  if (!interfaces.has(name)) throw new Error(`root ${name} not found`);
  const fields = flatFields(name).map((f) => ({
    ...f,
    ir: OVERRIDES.has(`${name}.${f.name}`) ? { kind: "value", nullable: false } : irOf(f.type, ctx),
  }));
  reachable.set(name, fields);
  const walk = (ir) => {
    if (ir.kind === "ref") visit(ir.name);
    if (ir.kind === "vec") walk(ir.of);
  };
  fields.forEach((f) => walk(f.ir));
}
const roots = Object.values(ROOTS).flat();
roots.forEach(visit);

// ---- cycles: a ref that closes a cycle goes through a Box ---------------------------------
const boxed = new Set(); // "Parent.field"
function findCycles() {
  const state = new Map();
  const dfs = (name, path) => {
    state.set(name, 1);
    for (const f of reachable.get(name)) {
      const walkTargets = (ir) => (ir.kind === "ref" ? [ir.name] : ir.kind === "vec" ? [] : []);
      for (const target of walkTargets(f.ir)) {
        if (state.get(target) === 1) boxed.add(`${name}.${f.name}`);
        else if (!state.has(target)) dfs(target, [...path, target]);
      }
    }
    state.set(name, 2);
  };
  for (const r of reachable.keys()) if (!state.has(r)) dfs(r, [r]);
}
findCycles();

// ---- emit Rust --------------------------------------------------------------------------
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

function rustType(ir, boxIt) {
  let inner;
  switch (ir.kind) {
    case "num": inner = "Number"; break;
    case "str": inner = "String"; break;
    case "bool": inner = "bool"; break;
    case "value": inner = "Value"; break;
    case "ref": inner = boxIt ? `Box<${ir.name}>` : ir.name; break;
    case "vec": inner = `Vec<${rustType({ ...ir.of, nullable: false }, boxIt)}>`; break;
  }
  return inner;
}

let out = `// @generated by tools/gen_types.mjs from garmin-connect 1.6.2's TypeScript declarations.
// Do not edit by hand: change the generator and run \`node tools/gen_types.mjs\`.
//
// Every field is optional. \`number\` is \`serde_json::Number\`, \`unknown\` is \`Value\`. A
// \`null\` from the server reads as absent and is not written back. Unknown keys are kept
// in \`extra\`.
#![allow(missing_docs)]

use super::UnknownFields;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value};

`;
const names = [...reachable.keys()].sort();
for (const name of names) {
  const fields = reachable.get(name);
  const used = new Set(["extra"]);
  out += `#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]\n#[non_exhaustive]\npub struct ${name} {\n`;
  const lines = [];
  const counts = [];
  for (const f of fields) {
    let id = snake(f.name);
    while (used.has(id)) id += "_";
    used.add(id);
    const ident = KEYWORDS.has(id) ? `r#${id}` : id;
    const boxIt = boxed.has(`${name}.${f.name}`);
    out += `    #[serde(rename = ${JSON.stringify(f.name)}, default, skip_serializing_if = "Option::is_none")]\n`;
    out += `    pub ${ident}: Option<${rustType(f.ir, boxIt)}>,\n`;
    counts.push(`self.${ident}.unknown_fields()`);
  }
  out += `    /// Keys the declaration does not know.\n    #[serde(flatten)]\n    pub extra: Map<String, Value>,\n}\n\n`;
  out += `impl super::sealed::Sealed for ${name} {}\n\n`;
  out += `impl UnknownFields for ${name} {\n    fn unknown_fields(&self) -> usize {\n        self.extra.len()${counts.map((c) => `\n            + ${c}`).join("")}\n    }\n}\n\n`;
}
writeFileSync(join(root, "src/types/generated.rs"), out);

// ---- synthetic fixtures: every declared key, a value of the declared type -----------------
let n = 0;
function sample(ir, depth = 0) {
  switch (ir.kind) {
    case "num": return n++ % 2 === 0 ? 1 + (n % 7) : 1.5 + (n % 7);
    case "str": return `s${n++}`;
    case "bool": return n++ % 2 === 0;
    case "value": return { k: n++ };
    case "vec": return [sample(ir.of, depth + 1)];
    case "ref": return build(ir.name, depth + 1);
  }
}
function build(name, depth = 0) {
  if (depth > 6) return {};
  const o = {};
  for (const f of reachable.get(name)) o[f.name] = sample(f.ir, depth);
  return o;
}
const fixtures = {};
for (const r of roots) fixtures[r] = build(r);
writeFileSync(join(root, "tests/golden/typed_fixtures.json"), JSON.stringify(fixtures, null, 2) + "\n");

console.log(`structs: ${names.length}; boxed fields: ${[...boxed].join(", ") || "none"}`);
console.log(`unresolved type names (read as Value): ${[...ctx.unresolved].join(", ") || "none"}`);
