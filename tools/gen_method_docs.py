#!/usr/bin/env python3
"""Write docs/reads.md and docs/writes.md from the doc comments of the public methods.

Run from the repository root: python3 tools/gen_method_docs.py
The tables are generated; fix a description by fixing the doc comment in src/.
"""
import glob
import re

SKIP_FILES = {"auth.rs", "http.rs", "sso.rs", "typed_methods.rs", "ext_args.rs"}
ORIGINAL_WRITES = {
    "delete_activity", "delete_workout", "update_weight", "update_hydration_log_ounces",
    "add_workout", "add_running_workout", "upload_activity",
}
# methods in a verified file whose own request was only run against the fake server
FAKE_SERVER_ONLY = {"add_weigh_in_raw"}
UNVERIFIED_FILES = {"ext_write_unverified.rs", "ext_write_nutrition.rs"}


def methods(path):
    text = open(path).read()
    out = []
    pattern = re.compile(
        r"((?:[ \t]*///[^\n]*\n)+)((?:[ \t]*#\[[^\]]*\]\n)*)[ \t]*pub async fn (\w+)", re.M
    )
    for m in pattern.finditer(text):
        name = m.group(3)
        if name.endswith("_typed"):
            continue
        doc = " ".join(l.strip()[3:].strip() for l in m.group(1).strip().splitlines())
        doc = re.sub(r"\*\*", "", doc)
        doc = re.sub(r"\[`([^`]+)`\]", r"`\1`", doc)
        first = re.split(r"(?<=[a-z0-9`)])\.\s", doc, maxsplit=1)[0].rstrip(".")
        out.append((name, first))
    return out


def typed_names(path):
    return set(re.findall(r"pub async fn (\w+)_typed", open(path).read()))


typed = typed_names("src/typed_methods.rs")
file_title = {
    "client.rs": "The original's own members",
    "ext_account.rs": "Account, gear, goals, badges, calendar, courses and plans",
    "ext_activities.rs": "Activities",
    "ext_wellness.rs": "Daily and weekly wellness",
    "extensions.rs": "Health and training metrics",
    "ext_write.rs": "Calendar and scheduled workouts",
    "ext_write_activity.rs": "Activities (writes)",
    "ext_write_body.rs": "Weigh-ins and blood pressure",
    "ext_write_course.rs": "Courses",
    "ext_write_device.rs": "Devices",
    "ext_write_gear.rs": "Gear",
    "ext_write_goal.rs": "Goals and zones",
    "ext_write_nutrition.rs": "Nutrition",
    "ext_write_sleep.rs": "Sleep",
    "ext_write_unverified.rs": "Not yet run against a real account",
}


def table(rows, with_typed, with_status=None):
    head = "| Method | What it does |" + (" Typed |" if with_typed else "") + (" Real account |" if with_status else "")
    sep = "|---|---|" + ("---|" if with_typed else "") + ("---|" if with_status else "")
    lines = [head, sep]
    for name, doc, has_typed, status in rows:
        cells = [f"`{name}`", doc.replace("|", "\\|")]
        if with_typed:
            cells.append("yes" if has_typed else "")
        if with_status:
            cells.append(status)
        lines.append("| " + " | ".join(cells) + " |")
    return "\n".join(lines)


def build(kind):
    sections, total = [], 0
    for path in sorted(glob.glob("src/*.rs")):
        base = path.split("/")[-1]
        if base in SKIP_FILES:
            continue
        is_write = base.startswith("ext_write")
        if kind == "writes" and base == "client.rs":
            is_write = True
        elif (kind == "writes") != is_write and not (kind == "reads" and base == "client.rs"):
            continue
        rows = []
        for name, doc in methods(path):
            if kind == "writes" and base == "client.rs":
                if name not in ORIGINAL_WRITES:
                    continue
            elif kind == "reads" and base == "client.rs":
                # the original's members are listed in the README; here only the reads
                if not name.startswith(("get_", "count_", "download_")):
                    continue
            elif kind == "reads" and not name.startswith(("get_", "search_", "convert_", "count_")):
                continue
            status = ""
            if base == "client.rs":
                status = "captures of the original only"
            elif is_write:
                status = "no (feature `unverified-writes`)" if base in UNVERIFIED_FILES else "yes, reverted"
                if name in FAKE_SERVER_ONLY:
                    status = "endpoint yes, this body fake server only"
            rows.append((name, doc, name in typed, status))
        if rows:
            total += len(rows)
            sections.append((file_title.get(base, base), rows))
    return sections, total


def render(kind, title, intro):
    sections, total = build(kind)
    parts = [f"# {title}\n", intro.format(total=total, extensions=total - 7), ""]
    for name, rows in sections:
        parts.append(f"## {name}\n")
        parts.append(table(rows, kind == "reads", kind == "writes"))
        parts.append("")
    return "\n".join(parts).rstrip() + "\n", total


reads, nr = render(
    "reads",
    "Reads",
    "{total} read methods (the original's reads and the extensions). Every method returns a "
    "`serde_json::Value`, wraps an error as `Error in <method>: <message>`, and (where the "
    "column says so) has a `*_typed` form that returns a struct. Generated from the doc comments by "
    "`tools/gen_method_docs.py`. The paths are in [endpoints.md](endpoints.md).",
)
writes, nw = render(
    "writes",
    "Writes",
    "{total} write methods: 7 of the original library and {extensions} extensions. The column *Real account* says whether the write was run against a real "
    "account, with everything reverted ([real-account.md](real-account.md)); the 14 that were not are behind "
    "the cargo feature `unverified-writes` and are outside the 1.x promise "
    "([stability.md](stability.md)). Generated from the doc comments by `tools/gen_method_docs.py`.",
)
open("docs/reads.md", "w").write(reads)
open("docs/writes.md", "w").write(writes)
print("reads", nr, "writes", nw)
