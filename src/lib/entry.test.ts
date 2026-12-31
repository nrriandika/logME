import { expect, test } from "vitest";
import type { CaptureOptions, Entry } from "./api";
import { addTags, emptyFields, isNewProject, toFields, toNewEntry } from "./entry";

test("tags are cleaned the way the core does it, and never doubled", () => {
  expect(addTags(["etl"], "#ETL, Größe a/b-c_1 bad!tail 123 # ")).toEqual(["etl", "größe", "a/b-c_1", "bad"]);
});

test("review tags come first and unfinished typing is saved too", () => {
  const fields = { ...emptyFields(), text: "x", project: " ", tags: ["etl", "impact", "win"], typed: "#last" };
  expect(toNewEntry(fields)).toEqual({ text: "x", project: null, category: null, tags: ["win", "impact", "etl", "last"] });
});

test("an entry goes through the form without changes", () => {
  const entry = { project: "GIS", category: null, tags: ["a", "inline"], listedTags: ["a"], body: "t #inline" } as Entry;
  expect(toNewEntry(toFields(entry))).toEqual({ text: "t #inline", project: "GIS", category: null, tags: ["a"] });
});

test("a project is new when no other has its name in any case", () => {
  const options = { projects: ["GIS"] } as CaptureOptions;
  expect([" gis ", "GI", "", "x"].map((p) => isNewProject(p, options))).toEqual([false, true, false, true]);
  expect(isNewProject("x", undefined)).toBe(false);
});
