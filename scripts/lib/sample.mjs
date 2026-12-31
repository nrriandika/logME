// Fictional work logs for the sample vault, the end-to-end test and the measurements.
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const DB = "Database Operations";
const DE = "Data Engineering";
const SE = "Spatial Engineering";
const SW = "Software Development";

/** [time, category, project, text, tags] */
const DAYS = [
  {
    tasks: ["[x] Profile the slow parcel query [[ArcSDE Maintenance]] #p1", "[>] Draft the schema mapping [[PostGIS Migration]] #p1"],
    entries: [
      ["08:40", "Meetings", null, "Planned the quarter with the GIS team. Migration work comes first, the portal second."],
      ["09:15", DB, "ArcSDE Maintenance", "Optimized spatial query using GiST index.\nExecution time reduced from 2.4s to 180ms."],
      ["13:30", DE, "PostGIS Migration", "Listed 48 feature classes to migrate. 6 of them have no primary key."],
    ],
    blockers: ["No write access to the staging database"],
    lessons: ["Run ANALYZE after creating a spatial index, otherwise the planner ignores it"],
  },
  {
    tasks: ["[>] Draft the schema mapping [[PostGIS Migration]] #p1", "[x] Rotate the backup credentials [[ArcSDE Maintenance]]"],
    entries: [
      ["09:05", DE, "PostGIS Migration", "Mapped the first 20 feature classes. Curved geometries need ST_CurveToLine before loading."],
      ["11:20", "Automation", "ArcSDE Maintenance", "Scheduled the nightly version compress. It replaces a manual step on Mondays.", ["improvement"]],
      ["15:45", "Documentation", "PostGIS Migration", "Wrote naming rules for tables, columns and constraints."],
    ],
    blockers: ["No write access to the staging database"],
    lessons: [],
  },
  {
    tasks: ["[x] Draft the schema mapping [[PostGIS Migration]] #p1", "[>] Add topology checks to the loader [[PostGIS Migration]] #p2"],
    entries: [
      ["08:50", DE, "PostGIS Migration", "Finished the schema mapping and had it reviewed.", ["win"]],
      ["10:30", SE, "Field Survey Import", "Fixed shifted survey points. The files used UTM zone 48S but were tagged 49S.\n\n```sql\nUPDATE survey_points\nSET geom = ST_Transform(ST_SetSRID(geom, 32748), 32749);\n```"],
      ["14:10", "Learning", null, "Read the PostGIS chapter on spatial partitioning."],
    ],
    blockers: ["No write access to the staging database", "Survey files arrive without metadata"],
    lessons: ["Check the EPSG code against a known control point before importing"],
  },
  {
    tasks: ["[>] Add topology checks to the loader [[PostGIS Migration]] #p2", "[x] Release portal 1.8 [[Web GIS Portal]] #p1"],
    entries: [
      ["09:30", SW, "Web GIS Portal", "Released 1.8 with vector tiles. First map load dropped from 6.1s to 1.9s on the office network.", ["win"]],
      ["13:15", DB, "ArcSDE Maintenance", "Removed 14 orphaned versions and ran a full compress."],
      ["16:00", "Meetings", "Web GIS Portal", "Demo for the estate managers. They no longer request printed block maps every month.", ["impact"]],
    ],
    blockers: [],
    lessons: ["Simplify geometry per zoom level before building tiles"],
  },
  {
    tasks: ["[>] Add topology checks to the loader [[PostGIS Migration]] #p2", "[x] Write the weekly backup report"],
    entries: [
      ["09:10", DE, "PostGIS Migration", "Loaded 12 feature classes into the test schema. Row counts match the source."],
      ["11:00", "Research & Development", "PostGIS Migration", "Compared COPY with ogr2ogr for bulk loads. COPY took 3 minutes for 1.2 million rows, ogr2ogr took 11."],
      ["15:20", "Documentation", "ArcSDE Maintenance", "Updated the restore runbook after a practice restore."],
    ],
    blockers: ["Survey files arrive without metadata"],
    lessons: [],
  },
  {
    tasks: ["[x] Add topology checks to the loader [[PostGIS Migration]] #p2", "[>] Review road network edits [[Field Survey Import]] #p3"],
    entries: [
      ["09:00", DE, "PostGIS Migration", "Added topology checks to the loader. The first run found 31 overlapping blocks."],
      ["13:40", SE, "Field Survey Import", "Agreed on a metadata template with the survey team."],
    ],
    blockers: ["VPN drops during long exports"],
    lessons: ["Split exports by estate so that a dropped connection costs minutes, not hours"],
  },
  {
    tasks: ["[>] Review road network edits [[Field Survey Import]] #p3", "[x] Test the point-in-time restore [[ArcSDE Maintenance]] #p1"],
    entries: [
      ["08:45", DB, "ArcSDE Maintenance", "Tested point-in-time restore on a copy of production. It finished in 42 minutes."],
      ["10:50", SW, "Web GIS Portal", "Added search by block code to the portal."],
      ["14:30", "Automation", "Field Survey Import", "Automated the survey import with a watched folder and a validation report. Manual work cut from 90 minutes to 10 minutes per batch."],
    ],
    blockers: ["VPN drops during long exports"],
    lessons: [],
  },
  {
    tasks: ["[ ] Review road network edits [[Field Survey Import]] #p3", "[ ] Prepare the cutover checklist [[PostGIS Migration]] #p1"],
    entries: [
      ["09:20", DE, "PostGIS Migration", "Migrated the remaining 16 feature classes to staging.", ["win"]],
      ["13:00", "Learning", null, "Finished the query planning module of the PostgreSQL course."],
      ["15:50", "Meetings", "PostGIS Migration", "Agreed on the cutover weekend with infrastructure."],
    ],
    blockers: [],
    lessons: ["Freeze edits before the final sync, not after"],
    tomorrow: ["[ ] Run the full validation on staging [[PostGIS Migration]] #p1"],
  },
];

export const PROJECTS = ["ArcSDE Maintenance", "PostGIS Migration", "Web GIS Portal", "Field Survey Import"];

export const iso = (d) => [d.getFullYear(), d.getMonth() + 1, d.getDate()].map((n) => String(n).padStart(2, "0")).join("-");

function put(root, path, text) {
  const file = join(root, path);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, text);
}

function dayText(date, day) {
  const title = new Intl.DateTimeFormat("en-GB", { weekday: "long", day: "numeric", month: "long", year: "numeric" }).format(date);
  const list = (items) => (items?.length ? `${items.map((i) => `- ${i}`).join("\n")}\n\n` : "");
  const entries = day.entries.map(([time, category, project, text, tags]) => {
    const meta = [project && `Project: [[${project}]]`, tags && `Tags: ${tags.map((t) => `#${t}`).join(" ")}`].filter(Boolean);
    return `### ${time} — ${category}\n\n${meta.length ? `${meta.join("\n")}\n\n` : ""}${text}\n\n`;
  });
  const text = `---
date: ${iso(date)}
type: daily
tags: [worklog]
---

# ${title}

## Today's Priorities

${list(day.tasks)}## Activity Log

${entries.join("")}## Blockers

${list(day.blockers)}## Lessons Learned

${list(day.lessons)}## Tomorrow's Focus

${list(day.tomorrow)}`;
  return `${text.trimEnd()}\n`;
}

/** Write `days` working days that end on `last`, repeating the set when more are asked for. */
export function writeSample(vault, last, days = DAYS.length) {
  const dates = [];
  for (const d = new Date(last); dates.length < days; d.setDate(d.getDate() - 1)) {
    if (d.getDay() % 6 !== 0) dates.unshift(new Date(d));
  }
  dates.forEach((date, i) => {
    const day = DAYS.at((i - days) % DAYS.length);
    const [y, m] = iso(date).split("-");
    put(vault, `logME/Daily/${y}/${m}/${iso(date)}.md`, dayText(date, day));
  });
  for (const name of PROJECTS) {
    put(vault, `logME/Projects/${name}.md`, `---\ntype: project\nstatus: active\ncreated: ${iso(dates[0])}\ntags: [project]\n---\n\n# ${name}\n\n## Goal\n\n## Notes\n`);
  }
}
